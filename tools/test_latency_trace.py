"""校验时延报告逐轮完整性。"""
import unittest

from run_latency_review import parse_samples


def round_trace(n, slices):
    lines = [f"cancel\t{phase}\t{n}\t178\tcancelled\ttrue" for phase in
             ("reader_source_identity", "start_parse_expand_compile", "runtime_tail", "runtime_decimal")]
    lines.append(f"slice-count\t{n}\t{slices}")
    lines.extend(f"slice\t64-instructions\t{n}:{i}\t90\tok\ttrue" for i in range(slices))
    lines.extend(f"gc\t{phase}\t{n}\t120\tok\ttrue" for phase in ("10000-live-pairs", "retired-pairs"))
    return lines


class LatencyTrace(unittest.TestCase):
    def setUp(self):
        self.lines = round_trace(0, 2) + round_trace(1, 3)

    def test_complete_rounds(self):
        rows = parse_samples("\n".join(self.lines), 2)
        self.assertEqual(len(rows), 17)
        self.assertEqual([s["index"] for s in rows if s["kind"] == "slice"], ["0:0","0:1","1:0","1:1","1:2"])

    def test_cannot_repeat_cancel_phase(self):
        self.lines[1] = self.lines[0]
        with self.assertRaises(ValueError):
            parse_samples("\n".join(self.lines), 2)

    def test_cannot_drop_last_slice(self):
        self.lines.pop(6)
        with self.assertRaises(ValueError):
            parse_samples("\n".join(self.lines), 2)

    def test_wrong_round_or_result(self):
        for wrong in ("cancel\truntime_tail\t1\t0\tcancelled\ttrue",
                      "cancel\truntime_tail\t0\t0\tcompleted\ttrue",
                      "cancel\truntime_tail\t0\t-1\tcancelled\ttrue",
                      "cancel\truntime_tail\t0\t0\tcancelled\tfalse"):
            with self.subTest(wrong=wrong), self.assertRaises(ValueError):
                lines = self.lines.copy()
                lines[2] = wrong
                parse_samples("\n".join(lines), 2)

    def test_round_must_include_both_gc_results(self):
        with self.assertRaises(ValueError):
            parse_samples("\n".join(self.lines[:-1]), 2)

    def test_unexpected_tail(self):
        with self.assertRaises(ValueError):
            parse_samples("\n".join(self.lines + [self.lines[-1]]), 2)


if __name__ == "__main__":
    unittest.main()
