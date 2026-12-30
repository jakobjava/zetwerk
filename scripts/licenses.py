"""Check the licence declarations in Cargo's locked Linux dependency graph."""
import json
from pathlib import Path
import subprocess
import sys

# The exact expressions that need separate terms are reviewed as a whole.
# Slash is Cargo's legacy spelling of OR. Reject unknown expressions by default.
ALLOWED = {
    "0BSD", "Apache-2.0", "Apache-2.0 WITH LLVM-exception", "BSD-2-Clause",
    "BSD-3-Clause", "BSL-1.0", "CC0-1.0", "CDLA-Permissive-2.0", "ISC",
    "MIT", "MIT-0", "MPL-2.0", "Unicode-3.0", "Unlicense", "Zlib",
    "(MIT OR Apache-2.0) AND Unicode-3.0", "Apache-2.0 AND MIT", "Apache-2.0 AND ISC",
}


def allowed(expression):
    if not expression:
        return False
    if expression in ALLOWED:
        return True
    # Only split flat disjunctions. A new combination needs review.
    if any(token in expression for token in ("(", ")", " AND ")):
        return False
    return any(part.strip() in ALLOWED for part in expression.replace("/", " OR ").split(" OR "))


def main():
    metadata = json.loads(subprocess.check_output([
        "cargo", "metadata", "--locked", "--offline", "--format-version", "1",
        "--filter-platform", "x86_64-unknown-linux-gnu",
    ]))
    errors = []
    for package in metadata["packages"]:
        if not allowed(package["license"]):
            errors.append(f"{package['name']} {package['version']}  {package['license']}")
    for family in ("source-sans", "source-code-pro"):
        path = Path("third_party/fonts", family, "LICENSE.md")
        if "SIL OPEN FONT LICENSE" not in path.read_text().upper():
            errors.append(str(path))
    if errors:
        sys.exit("Review the licences of\n" + "\n".join(errors))
    print(f"Checked {len(metadata['packages'])} Cargo declarations and both font licences")


if __name__ == "__main__":
    main()
