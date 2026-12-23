#!/usr/bin/env python3
"""Summarise and compare CSV files written by benchmarks/sample.c.

Standard library only, Python 3.9 or later. See benchmarks/ANALYZE.md.
Exit status: 0 done, 1 budget exceeded, 2 invalid input or pass.
"""
import argparse
import hashlib
import json
import math
import re
import statistics
import sys
from pathlib import Path

HEADER = ("pid,elapsed_ms,physical_bytes,rss_bytes,cpu_user_ms,cpu_system_ms,"
          "cpu_pct_one_core,package_idle_wakeups")
WHOLE = re.compile(r"[0-9]+")
DECIMAL = re.compile(r"[0-9]+(\.[0-9]+)?")
# Budgets of docs/03-validation.md: metric, limit, whether the limit itself passes.
BUDGETS = {
    "idle": [("physical_p95", 15e6, True), ("cpu_pct", 0.1, False),
             ("wakeups_per_s", 1.0, False)],
    "active": [("physical_max", 30e6, False)],
}
LABELS = {
    "duration_s": "Durée (s)", "samples": "Relevés mémoire",
    "physical_median": "Empreinte médiane (Mo)", "physical_p95": "Empreinte p95 (Mo)",
    "physical_min": "Empreinte min (Mo)", "physical_max": "Empreinte max (Mo)",
    "physical_slope_per_h": "Pente empreinte (Mo/h)",
    "rss_median": "RSS médiane (Mo)", "rss_max": "RSS max (Mo)",
    "cpu_pct": "CPU (% d'un cœur)", "cpu_pct_max": "CPU, pire intervalle (%)",
    "wakeups_per_s": "Réveils package idle (/s)",
}
COMPARED = ["physical_median", "physical_p95", "physical_max", "cpu_pct", "wakeups_per_s"]
# Two-sided 95 % Student quantiles for 1 to 30 degrees of freedom.
STUDENT = [12.706, 4.303, 3.182, 2.776, 2.571, 2.447, 2.365, 2.306, 2.262, 2.228,
           2.201, 2.179, 2.160, 2.145, 2.131, 2.120, 2.110, 2.101, 2.093, 2.086,
           2.080, 2.074, 2.069, 2.064, 2.060, 2.056, 2.052, 2.048, 2.045, 2.042]


class Invalid(Exception):
    """The input cannot support a result."""


def number(text, pattern, where):
    if not pattern.fullmatch(text):
        raise Invalid(f"{where} : valeur « {text} » invalide")
    return int(text) if pattern is WHOLE else float(text)


def read(path, intervals=None):
    """Rows as (elapsed_ms, physical, rss, cpu_ms, wakeups); no delta on the first."""
    try:
        text = Path(path).read_text(encoding="utf-8")
    except (OSError, UnicodeDecodeError) as error:
        raise Invalid(f"lecture impossible ({type(error).__name__})") from error
    if not text.endswith("\n"):
        raise Invalid("fichier vide ou dernière ligne tronquée")
    lines = text.splitlines()
    if lines[0] != HEADER:
        raise Invalid("en-tête différent de celui de sample.c")
    rows, pid = [], None
    for at, line in enumerate(lines[1:], 2):
        where = f"ligne {at}"
        cells = line.split(",")
        if len(cells) != 8:
            raise Invalid(f"{where} : 8 champs attendus, {len(cells)} trouvés")
        this = number(cells[0], WHOLE, where)
        elapsed = number(cells[1], DECIMAL, where)
        physical, rss = (number(c, WHOLE, where) for c in cells[2:4])
        if pid is None:
            pid = this
        if this != pid:
            raise Invalid(f"{where} : le PID change")
        if not physical:
            raise Invalid(f"{where} : empreinte nulle")
        if not rows:
            if elapsed or any(cells[4:]):
                raise Invalid(f"{where} : la référence doit être à 0 ms, sans delta")
            rows.append((elapsed, physical, rss, None, None))
            continue
        span = elapsed - rows[-1][0]
        if span <= 0:
            raise Invalid(f"{where} : le temps n'avance pas")
        user, system, percent = (number(c, DECIMAL, where) for c in cells[4:7])
        if abs(percent - 100 * (user + system) / span) > 1e-3 + 1e-3 * percent:
            raise Invalid(f"{where} : le CPU % contredit les temps CPU")
        wakeups = number(cells[7], WHOLE, where)
        rows.append((elapsed, physical, rss, user + system, wakeups))
    if len(rows) < 2:
        raise Invalid("aucun intervalle complet")
    if intervals is not None and len(rows) - 1 != intervals:
        raise Invalid(f"{len(rows) - 1} intervalles au lieu de {intervals}, passe incomplète")
    return rows


def combine(series):
    """Add helper processes sampled in parallel, row by row."""
    first = series[0]
    step = statistics.median(b[0] - a[0] for a, b in zip(first, first[1:]))
    for other in series[1:]:
        if len(other) != len(first):
            raise Invalid("les processus d'une passe n'ont pas le même nombre de relevés")
        if any(abs(a[0] - b[0]) > step / 2 for a, b in zip(first, other)):
            raise Invalid("les relevés des processus d'une passe sont décalés")
    return [(rows[0][0], *(None if rows[0][k] is None else sum(r[k] for r in rows)
                           for k in range(1, 5))) for rows in zip(*series)]


def percentile(values, q):
    """Nearest rank: always an observed value, never an interpolation."""
    return sorted(values)[max(0, math.ceil(q * len(values)) - 1)]


def slope(xs, ys):
    mx, my = statistics.fmean(xs), statistics.fmean(ys)
    return (sum((x - mx) * (y - my) for x, y in zip(xs, ys))
            / sum((x - mx) ** 2 for x in xs))


def summarise(rows, skip_s=0.0):
    # The first kept row becomes the reference: its delta covers skipped time.
    rows = [r for r in rows if r[0] >= skip_s * 1000]
    if len(rows) < 2:
        raise Invalid("aucun intervalle après la mise à l'écart du début")
    deltas = rows[1:]
    spans = [b[0] - a[0] for a, b in zip(rows, deltas)]
    total = rows[-1][0] - rows[0][0]
    physical = [r[1] for r in rows]
    rss = [r[2] for r in rows]
    notes = []
    if len(rows) < 20:
        notes.append("moins de 20 relevés : le p95 est simplement le maximum")
    if max(spans) > 1.5 * statistics.median(spans):
        notes.append("intervalles irréguliers : sonde retardée")
    return {
        "duration_s": total / 1000, "samples": len(rows),
        "physical_median": statistics.median(physical),
        "physical_p95": percentile(physical, 0.95),
        "physical_min": min(physical), "physical_max": max(physical),
        "physical_slope_per_h": slope([r[0] / 3.6e6 for r in rows], physical),
        "rss_median": statistics.median(rss), "rss_max": max(rss),
        # Total time over total duration, not a mean of percentages.
        "cpu_pct": 100 * sum(r[3] for r in deltas) / total,
        "cpu_pct_max": max(100 * r[3] / s for r, s in zip(deltas, spans)),
        "wakeups_per_s": 1000 * sum(r[4] for r in deltas) / total,
        "notes": notes,
    }


def load(spec, args, seen):
    """One pass: a CSV, or comma-separated CSVs of processes sampled together."""
    paths = spec.split(",")
    series = [read(p, args.intervals) for p in paths]
    for path in paths:
        digest = hashlib.sha256(Path(path).read_bytes()).hexdigest()
        if digest in seen:
            raise Invalid(f"même contenu que {seen[digest]}")
        seen[digest] = Path(path).name
    result = summarise(combine(series), args.skip)
    if len(series) > 1:
        result["notes"].append(f"somme de {len(series)} processus relevés en parallèle")
    return result


def name(spec):
    return " + ".join(Path(p).name for p in spec.split(","))


def report(args):
    passes, rejected, seen = [], [], {}
    for spec in args.passes:
        try:
            passes.append({"pass": name(spec), **load(spec, args, seen)})
        except Invalid as error:
            rejected.append({"pass": name(spec), "reason": str(error)})
    summary = {}
    for key in LABELS if passes else ():
        values = [p[key] for p in passes]
        summary[key] = {"median": statistics.median(values),
                        "min": min(values), "max": max(values)}
    budget = []
    for key, limit, inclusive in BUDGETS.get(args.budget, ()):
        for p in passes:
            met = p[key] <= limit if inclusive else p[key] < limit
            budget.append({"pass": p["pass"], "metric": key, "value": p[key],
                           "limit": limit, "inclusive": inclusive, "met": met})
    return {"valid": len(passes), "total": len(args.passes), "passes": passes,
            "rejected": rejected, "summary": summary, "budget": budget}


def ratio(pairs, minimum, claim):
    """Geometric mean of baseline / candidate with a paired 95 % interval."""
    if any(b <= 0 or c <= 0 for b, c in pairs):
        return {"reason": "valeur nulle dans une passe, rapport non défini"}
    logs = [math.log(b / c) for b, c in pairs]
    centre = statistics.fmean(logs)
    out = {"ratios": [b / c for b, c in pairs], "ratio": math.exp(centre)}
    if len(logs) < 2:
        out["reason"] = "une seule paire, pas d'intervalle"
        return out
    t = STUDENT[min(len(logs) - 1, len(STUDENT)) - 1]
    half = t * statistics.stdev(logs) / math.sqrt(len(logs))
    out["low"] = math.exp(centre - half)
    # A very wide interval may not fit in a float.
    out["high"] = math.exp(centre + half) if centre + half < 700 else None
    if claim is not None:
        if len(logs) < minimum:
            out["reason"] = f"{len(logs)} paires, {minimum} demandées"
        out["claim_supported"] = len(logs) >= minimum and out["low"] >= claim
    return out


def compare(args):
    pairs, seen = [], {}
    for at, specs in enumerate(args.pair, 1):
        sides = []
        for spec in specs:
            try:
                sides.append({"pass": name(spec), **load(spec, args, seen)})
            except Invalid as error:
                raise Invalid(f"paire {at}, {name(spec)} : {error}") from error
        a, b = (s["duration_s"] for s in sides)
        if abs(a - b) > 0.05 * max(a, b):
            raise Invalid(f"paire {at} : durées trop différentes ({a:.0f} s et {b:.0f} s)")
        pairs.append(sides)
    metrics = {key: ratio([(a[key], b[key]) for a, b in pairs], args.min_pairs, args.claim)
               for key in COMPARED}
    return {"claim": args.claim, "metrics": metrics,
            "pairs": [{"baseline": a, "candidate": b} for a, b in pairs]}


def show(key, value):
    if key.startswith(("physical", "rss")):
        return f"{value / 1e6:.2f}"
    if key == "samples":
        return f"{value:g}"
    return f"{value:.1f}" if key == "duration_s" else f"{value:.4f}"


def table(head, rows):
    # A file name may contain a pipe, which would break the table.
    lines = [head, ["---"] * len(head), *rows]
    return ["| " + " | ".join(str(c).replace("|", "\\|") for c in r) + " |" for r in lines] + [""]


def report_text(data):
    out = [f"Essais valides : {data['valid']} sur {data['total']}. 1 Mo = 1 000 000 octets.", ""]
    if data["passes"]:
        out += table(["Mesure", *(p["pass"] for p in data["passes"]), "Médiane", "Min", "Max"],
                     [[label, *(show(key, p[key]) for p in data["passes"]),
                       *(show(key, data["summary"][key][k]) for k in ("median", "min", "max"))]
                      for key, label in LABELS.items()])
    if data["budget"]:
        out += table(["Budget", "Passe", "Valeur", "Limite", "Verdict"],
                     [[LABELS[b["metric"]], b["pass"], show(b["metric"], b["value"]),
                       ("≤ " if b["inclusive"] else "< ") + show(b["metric"], b["limit"]),
                       "tenu" if b["met"] else "dépassé"] for b in data["budget"]])
    out += [f"- Écarté, {r['pass']} : {r['reason']}." for r in data["rejected"]]
    out += [f"- {p['pass']} : {n}." for p in data["passes"] for n in p["notes"]]
    return "\n".join(out).rstrip()


def compare_text(data):
    rows = []
    for key, m in data["metrics"].items():
        interval = "indisponible"
        if "low" in m:
            high = "∞" if m["high"] is None else f"{m['high']:.2f}"
            interval = f"{m['low']:.2f} à {high}"
        verdict = {True: "soutenue", False: "non soutenue"}.get(m.get("claim_supported"), "")
        rows.append([LABELS[key].split(" (")[0], f"{m['ratio']:.2f}" if "ratio" in m else "",
                     interval, verdict, m.get("reason", "")])
    claim = "Revendication" + (f" ≥ {data['claim']:g}×" if data["claim"] is not None else "")
    out = [f"Rapport référence / candidat sur {len(data['pairs'])} paires. "
           "Au-dessus de 1, le candidat consomme moins.", ""]
    out += table(["Mesure", "Rapport", "Intervalle 95 %", claim, "Motif"], rows)
    out += table(["Paire", "Référence", "Candidat", "Mesure", "Réf.", "Cand."],
                 [[i, p["baseline"]["pass"], p["candidate"]["pass"], LABELS[key],
                   show(key, p["baseline"][key]), show(key, p["candidate"][key])]
                  for i, p in enumerate(data["pairs"], 1) for key in COMPARED])
    out += [f"- {s['pass']} : {n}." for p in data["pairs"] for s in p.values()
            for n in s["notes"]]
    return "\n".join(out).rstrip()


def at_least(kind, low):
    def parse(text):
        value = kind(text)
        if not low <= value < math.inf:
            raise ValueError
        return value
    parse.__name__ = f"nombre >= {low}"
    return parse


def main(argv=None):
    parser = argparse.ArgumentParser(description="Analyse les CSV de benchmarks/sample.c.")
    shared = argparse.ArgumentParser(add_help=False)
    shared.add_argument("--intervals", type=at_least(int, 1), metavar="N",
                        help="nombre demandé à sample, refuse une passe incomplète")
    shared.add_argument("--skip", type=at_least(float, 0), default=0.0, metavar="S",
                        help="secondes de stabilisation à écarter au début")
    shared.add_argument("--json", action="store_true", help="octets bruts, format JSON")
    commands = parser.add_subparsers(dest="command", required=True)
    one = commands.add_parser("report", parents=[shared], help="résumer des passes")
    one.add_argument("passes", nargs="+", metavar="CSV[,AUXILIAIRE...]")
    one.add_argument("--budget", choices=sorted(BUDGETS), help="vérifier un budget")
    two = commands.add_parser("compare", parents=[shared], help="comparer des passes appariées")
    two.add_argument("--pair", nargs=2, action="append", required=True,
                     metavar=("REFERENCE", "CANDIDAT"), help="à répéter pour chaque paire")
    two.add_argument("--claim", type=at_least(float, 1), metavar="X",
                     help="tester « au moins X fois moins »")
    two.add_argument("--min-pairs", type=at_least(int, 2), default=6, metavar="N",
                     help="paires exigées pour une revendication (6)")
    args = parser.parse_args(argv)
    try:
        data = report(args) if args.command == "report" else compare(args)
    except Invalid as error:
        print(f"Erreur : {error}.", file=sys.stderr)
        return 2
    if args.json:
        print(json.dumps(data, ensure_ascii=False, indent=2, allow_nan=False))
    else:
        print(report_text(data) if args.command == "report" else compare_text(data))
    if data.get("rejected"):
        return 2
    return 0 if all(b["met"] for b in data.get("budget", ())) else 1


if __name__ == "__main__":
    # Python on a Mac started with LANG=C would refuse the accents.
    sys.stdout.reconfigure(encoding="utf-8")
    sys.stderr.reconfigure(encoding="utf-8")
    sys.exit(main())
