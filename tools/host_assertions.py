"""在一个已通过的宿主测试函数内定位原断言，包括换行的身份比较。"""
import re


def marker_lines(lines, start, end, marker):
    if marker.startswith("::ptr_eq(") and marker.endswith(")"):
        # 这些标记只含标识符、引用和调用。保留每个操作数与标点的次序。
        tokens = re.findall(r"\w+|::|[^\s]", marker)
        pattern = r"\s*".join(re.escape(token) for token in tokens)
        body = "\n".join(lines[start:end])
        return [start + 1 + body.count("\n", 0, match.start()) for match in re.finditer(pattern, body)]
    return [i + 1 for i in range(start, end) if marker in lines[i]]
