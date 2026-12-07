"""Replay independently ordered public transport evidence."""

import sys

from replay import main

legacy = sys.argv[-1] == "--old-format"
if legacy:
    sys.argv.pop()
main(transport_version=1 if legacy else 2, check_order=True)
