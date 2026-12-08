"""用独立 ZIP 实现为 Rust 文件端口合同准备和重读归档。"""
import sys
import zipfile

path, operation, name = sys.argv[1:]
mode = {"list": "r", "read": "r", "create": "w", "append": "a"}[operation]
with zipfile.ZipFile(path, mode) as archive:
    if operation == "list":
        for member in archive.namelist():
            print(member)
    elif operation == "read":
        sys.stdout.buffer.write(archive.read(name))
    elif operation == "append":
        archive.writestr(name, sys.stdin.buffer.read())
