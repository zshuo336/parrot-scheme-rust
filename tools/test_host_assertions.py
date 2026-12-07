import unittest

from host_assertions import marker_lines


class HostAssertions(unittest.TestCase):
    def test_source_line_uses_both_operands_and_the_selected_function(self):
        marker = "::ptr_eq(error.cause.as_ref().unwrap(), &cause)"
        lines = ["assert!(ErrorCause" + marker + ");", "fn f() {", "    assert!(ErrorCause::ptr_eq(",
                 "        error.cause.as_ref().unwrap(),", "        &cause", "    ));", "}"]
        self.assertEqual(marker_lines(lines, 1, 6, marker), [3])
        self.assertEqual(marker_lines(lines, 0, 1, marker), [1])
        self.assertEqual(marker_lines(lines, 1, 4, marker), [])
        self.assertEqual(marker_lines(lines, 1, 6, marker.replace("&cause", "&other")), [])

    def test_ordinary_markers_keep_original_line_matching(self):
        self.assertEqual(marker_lines(["a.wait()", "b.wait()", "a.wait()"], 0, 3, "a.wait("), [1, 3])


if __name__ == "__main__":
    unittest.main()
