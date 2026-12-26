import importlib.util
import unittest
from pathlib import Path

PATH = Path(__file__).resolve().parents[2] / "scripts" / "launch-check.py"
spec = importlib.util.spec_from_file_location("launch_check", PATH)
check = importlib.util.module_from_spec(spec)
spec.loader.exec_module(check)

HOME, AWAY = (check.MID - 52, 0), (check.MID - 184, 152)


def picture(*places):
    """A light screen with a dark word in its menu bar and notches at these places."""
    pixels = bytearray(b"\xc8" * (check.W * check.H))
    for x, y, w, h in [(20, 6, 14, 10), *((x, y, 104, 22) for x, y in places)]:
        for row in range(y, y + h):
            pixels[row * check.W + x : row * check.W + x + w] = bytes(w)
    return bytes(pixels)


EMPTY = picture().translate(check.BLACK)


def film(*parts):
    """Parts are (picture count, places); the screen changes 60 times a second."""
    frames = [check.Frame(picture(*places), EMPTY) for count, *places in parts for _ in range(count)]
    return [i / 60 for i in range(len(frames))], frames


class Places(unittest.TestCase):
    def test_a_notch_is_home_shifted_or_gone(self):
        for places, state, shift in [
            ([HOME], "home", None),
            ([AWAY], "shifted", (-132, 152)),
            ([], "gone", None),
        ]:
            frame = check.Frame(picture(*places), EMPTY)
            self.assertEqual((frame.state, frame.shift), (state, shift))

    def test_one_shifted_picture_is_a_case(self):
        times, frames = film((30,), (91, HOME), (1, AWAY), (60, HOME), (30,), (150, HOME), (30,))
        cuts = check.launches(times, frames)
        self.assertEqual(cuts, [[30, 181], [212, 361]])
        cases = [check.study(times, frames, *cut)["cases"] for cut in cuts]
        self.assertEqual(cases, [[121], []])

    def test_a_blink_is_a_case_and_not_a_new_launch(self):
        times, frames = film((30,), (90, HOME), (2,), (60, HOME), (30,))
        (cut,) = check.launches(times, frames)
        self.assertEqual(check.study(times, frames, *cut)["cases"], [120, 121])

    def test_a_launch_cut_short_does_not_count(self):
        times, frames = film((30,), (60, HOME), (30,))
        (cut,) = check.launches(times, frames)
        self.assertFalse(check.study(times, frames, *cut)["valid"])


if __name__ == "__main__":
    unittest.main()
