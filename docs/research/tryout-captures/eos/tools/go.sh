#!/bin/sh
# go.sh NAME DIR END "t|cmd"... : start run.py in the background and wait until it has reset
cd "$(dirname "$0")"; touch marker
(python3 -I run.py "$@" > run.log 2>&1 &); sleep 7; echo ready
