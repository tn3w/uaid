# Copyright the uaid contributors
# SPDX-License-Identifier: Apache-2.0

import sys

import atheris

with atheris.instrument_imports():
    import uaid


def check(data):
    agent = data.decode(errors="replace")
    assert uaid.identify(agent)["bot"] == uaid.is_bot(agent)
    uaid.verify(agent, "66.249.66.1")


atheris.Setup(sys.argv, check)
atheris.Fuzz()
