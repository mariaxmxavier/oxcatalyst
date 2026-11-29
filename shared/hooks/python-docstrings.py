"""Report common missing Google-style Python docstring sections."""
import ast
import re
import sys


def inspect(path):
    """Collect findings for a Python source file."""
    try:
        with open(path, encoding="utf-8") as source:
            tree = ast.parse(source.read(), filename=path)
    except (OSError, UnicodeError, SyntaxError):
        return []
    findings = []
    if not ast.get_docstring(tree):
        findings.append(f"{path}:1: missing module docstring")
    for node in ast.walk(tree):
        if not isinstance(node, (ast.FunctionDef, ast.AsyncFunctionDef, ast.ClassDef)) or node.name.startswith("_"):
            continue
        doc = ast.get_docstring(node)
        prefix = f"{path}:{node.lineno}: {node.name}"
        if not doc:
            findings.append(f"{prefix}: missing docstring")
            continue
        if isinstance(node, ast.ClassDef):
            continue
        args = [a.arg for a in (*node.args.posonlyargs, *node.args.args, *node.args.kwonlyargs) if a.arg not in ("self", "cls")]
        if node.args.vararg:
            args.append(node.args.vararg.arg)
        if node.args.kwarg:
            args.append(node.args.kwarg.arg)
        for arg in args:
            if not re.search(r"(?m)^\s*\*{0,2}" + re.escape(arg) + r"(?:\s*\([^\n]*\))?\s*:", doc) or not re.search(r"(?m)^\s*Args:\s*$", doc):
                findings.append(f"{prefix}: missing Args entry for {arg}")
        body = list(ast.walk(node))
        yields = any(isinstance(n, (ast.Yield, ast.YieldFrom)) for n in body)
        returns = any(isinstance(n, ast.Return) and n.value is not None for n in body)
        section = "Yields" if yields else "Returns" if returns else None
        if section and not re.search(r"(?m)^\s*" + section + r":\s*$", doc):
            findings.append(f"{prefix}: missing {section} section")
        if any(isinstance(n, ast.Raise) for n in body) and not re.search(r"(?m)^\s*Raises:\s*$", doc):
            findings.append(f"{prefix}: missing Raises section")
    return findings


if __name__ == "__main__":
    print("\n".join(item for path in sys.argv[1:] for item in inspect(path))[:4000])
