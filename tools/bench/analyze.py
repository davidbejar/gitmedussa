#!/usr/bin/python3
"""Summarise a benchmark results folder. Standard library only, Python 3.9 syntax."""
import sys


def median(values):
    raise NotImplementedError


def stats(values):
    raise NotImplementedError


def analyze_folder(folder, results_root=None, write=True):
    raise NotImplementedError


def update_index(results_root):
    raise NotImplementedError


def main(argv):
    raise NotImplementedError


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
