import contextlib
import io
import json
import math
import subprocess
import sys
import tempfile
import unittest
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
import analyze  # noqa: E402


def csv(physical, cpu=1.0, wakeups=2, step=5000.0, pid=42):
    """Synthetic data, in the exact format printed by sample.c."""
    lines = [analyze.HEADER, f"{pid},0.0000,{physical[0]},{physical[0] * 2},,,,"]
    for i, value in enumerate(physical[1:], 1):
        lines.append(f"{pid},{i * step:.4f},{value},{value * 2},{cpu * 0.75:.6f},"
                     f"{cpu * 0.25:.6f},{100 * cpu / step:.6f},{wakeups}")
    return "\n".join(lines) + "\n"


class Case(unittest.TestCase):
    def setUp(self):
        folder = tempfile.TemporaryDirectory()
        self.addCleanup(folder.cleanup)
        self.folder = Path(folder.name)

    def file(self, name, text):
        path = self.folder / name
        path.write_text(text, encoding="utf-8")
        return str(path)

    def run_main(self, *args):
        out, err = io.StringIO(), io.StringIO()
        with contextlib.redirect_stdout(out), contextlib.redirect_stderr(err):
            status = analyze.main(list(args))
        return status, out.getvalue(), err.getvalue()

    def refused(self, text, reason, **options):
        with self.assertRaisesRegex(analyze.Invalid, reason):
            analyze.read(self.file("bad.csv", text), **options)


class Reading(Case):
    def test_summary(self):
        rows = analyze.read(self.file("a.csv", csv([10, 30, 20, 40])), 3)
        s = analyze.summarise(rows)
        self.assertEqual((s["duration_s"], s["samples"]), (15, 4))
        self.assertEqual((s["physical_median"], s["physical_p95"]), (25, 40))
        self.assertEqual((s["physical_min"], s["physical_max"], s["rss_max"]), (10, 40, 80))
        self.assertAlmostEqual(s["cpu_pct"], 0.02)
        self.assertAlmostEqual(s["wakeups_per_s"], 0.4)

    def test_cpu_is_weighted_by_time(self):
        rows = [(0, 1, 1, None, None), (1000, 1, 1, 100, 0), (10000, 1, 1, 0, 9)]
        s = analyze.summarise(rows)
        self.assertAlmostEqual(s["cpu_pct"], 1)
        self.assertAlmostEqual(s["cpu_pct_max"], 10)
        self.assertAlmostEqual(s["wakeups_per_s"], 0.9)
        self.assertTrue(any("irréguliers" in n for n in s["notes"]))

    def test_skip_drops_the_delta_of_the_new_reference(self):
        rows = [(0, 90, 1, None, None), (1000, 50, 1, 500, 50), (2000, 10, 1, 10, 1)]
        s = analyze.summarise(rows, 0.5)
        self.assertEqual((s["duration_s"], s["physical_max"]), (1, 50))
        self.assertAlmostEqual(s["cpu_pct"], 1)
        with self.assertRaises(analyze.Invalid):
            analyze.summarise(rows, 2)

    def test_percentile_and_slope(self):
        self.assertEqual(analyze.percentile(range(1, 101), 0.95), 95)
        self.assertEqual(analyze.percentile(range(1, 21), 0.95), 19)
        self.assertEqual(analyze.percentile([7], 0.95), 7)
        self.assertAlmostEqual(analyze.slope([0, 1, 2], [5, 8, 11]), 3)

    def test_refuses_damaged_files(self):
        good = csv([10, 20, 30])
        self.refused("", "tronquée")
        self.refused(good[:-1], "tronquée")
        self.refused(good.replace("rss", "ram"), "en-tête")
        self.refused(good.replace("42,10000", "43,10000"), "PID")
        self.refused(good.replace("10000.0000", "4000.0000"), "temps")
        self.refused(good.replace("0.020000,", "0.500000,"), "contredit")
        self.refused(good.replace("0.750000", "nan"), "invalide")
        self.refused(good.replace("0.750000", ""), "invalide")
        self.refused(good.replace(",20,40,", ",0,40,"), "nulle")
        self.refused(good + "42,15000\n", "8 champs")
        self.refused(analyze.HEADER + "\n", "aucun intervalle")
        self.refused(csv([10]), "aucun intervalle")
        self.refused(good, "incomplète", intervals=180)
        with self.assertRaisesRegex(analyze.Invalid, "FileNotFoundError"):
            analyze.read(str(self.folder / "absent.csv"))

    def test_helpers_are_added(self):
        main, helper = csv([10, 20]), csv([1, 2], cpu=3.0, pid=7)
        spec = ",".join([self.file("a.csv", main), self.file("b.csv", helper)])
        _, out, _ = self.run_main("report", spec, "--json")
        p = json.loads(out)["passes"][0]
        self.assertEqual((p["physical_min"], p["physical_max"]), (11, 22))
        self.assertAlmostEqual(p["cpu_pct"], 0.08)
        late = analyze.read(self.file("c.csv", csv([1, 2], step=9000.0)))
        with self.assertRaisesRegex(analyze.Invalid, "décalés"):
            analyze.combine([analyze.read(self.file("a.csv", main)), late])
        with self.assertRaisesRegex(analyze.Invalid, "nombre"):
            analyze.combine([late, late[:1]])


class Reports(Case):
    def test_budget_limits_and_status(self):
        at = self.file("at.csv", csv([15_000_000] * 3))
        self.assertEqual(self.run_main("report", at, "--budget", "idle")[0], 0)
        over = self.file("over.csv", csv([15_000_001] * 3))
        status, out, _ = self.run_main("report", at, over, "--budget", "idle")
        self.assertEqual((status, out.count("dépassé")), (1, 1))
        busy = self.file("busy.csv", csv([1000] * 3, cpu=5.0))  # exactly 0.1 %
        self.assertEqual(self.run_main("report", busy, "--budget", "idle")[0], 1)
        peak = self.file("peak.csv", csv([1000, 30_000_000, 1000]))
        self.assertEqual(self.run_main("report", peak, "--budget", "active")[0], 1)

    def test_rejected_pass_is_listed_and_not_counted(self):
        good = self.file("good.csv", csv([10, 20]))
        copy = self.file("copy.csv", csv([10, 20]))
        status, out, _ = self.run_main("report", good, copy)
        self.assertEqual(status, 2)
        self.assertIn("Essais valides : 1 sur 2", out)
        self.assertIn("même contenu que good.csv", out)
        status, out, _ = self.run_main("report", str(self.folder / "absent.csv"))
        self.assertEqual(status, 2)
        self.assertIn("0 sur 1", out)

    def test_command_line_without_utf8_locale(self):
        path = self.file("a|b.csv", csv([10, 20]))
        done = subprocess.run([sys.executable, analyze.__file__, "report", path],
                              env={"LC_ALL": "C", "PYTHONUTF8": "0"},
                              capture_output=True, check=True)
        self.assertIn("a\\|b.csv", done.stdout.decode("utf-8"))


class Comparison(Case):
    def test_paired_interval(self):
        # Ratios 8 and 12.5: centre 10, Student quantile 12.706 for one degree.
        r = analyze.ratio([(80, 10), (125, 10)], 2, 10)
        half = 12.706 * math.log(12.5 / 8) / 2
        self.assertAlmostEqual(r["ratio"], 10)
        self.assertAlmostEqual(r["low"], 10 * math.exp(-half))
        self.assertAlmostEqual(r["high"], 10 * math.exp(half))
        self.assertFalse(r["claim_supported"])

    def test_claim_needs_lower_bound_and_enough_pairs(self):
        strong = [(1100 + i, 100) for i in range(6)]
        self.assertTrue(analyze.ratio(strong, 6, 10)["claim_supported"])
        self.assertFalse(analyze.ratio(strong[:5], 6, 10)["claim_supported"])
        # Mean above 10, lower bound below.
        noisy = [(b, 100) for b in (700, 900, 1500, 1600, 1400, 1300)]
        r = analyze.ratio(noisy, 6, 10)
        self.assertGreater(r["ratio"], 10)
        self.assertFalse(r["claim_supported"])

    def test_undefined_values_have_a_reason(self):
        self.assertIn("nulle", analyze.ratio([(1, 0)], 6, None)["reason"])
        self.assertNotIn("low", analyze.ratio([(2, 1)], 6, None))
        self.assertIsNone(analyze.ratio([(1e300, 1), (1, 1e300)], 6, None)["high"])

    def test_command(self):
        args = ["compare", "--claim", "10"]
        for i in range(6):
            args += ["--pair", self.file(f"ref{i}.csv", csv([110_000_000 + i] * 3)),
                     self.file(f"nox{i}.csv", csv([10_000_000 + i] * 3, wakeups=0))]
        status, out, _ = self.run_main(*args)
        self.assertEqual(status, 0)
        self.assertIn("| Empreinte p95 | 11.00 | 11.00 à 11.00 | soutenue |", out)
        self.assertIn("valeur nulle", out)
        self.assertEqual(self.run_main(*args, "--json")[0], 0)

    def test_refuses_bad_pairs(self):
        a = self.file("a.csv", csv([10, 20]))
        long = self.file("long.csv", csv([10, 20, 30]))
        status, _, err = self.run_main("compare", "--pair", a, long)
        self.assertEqual(status, 2)
        self.assertIn("durées", err)
        self.assertIn("même contenu", self.run_main("compare", "--pair", a, a)[2])


if __name__ == "__main__":
    unittest.main()
