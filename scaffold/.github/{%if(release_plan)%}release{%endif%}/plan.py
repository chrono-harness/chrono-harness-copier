"""Run the installed release plan command."""
import os


if __name__ == "__main__":
    os.execlp("chrono-host-release", "chrono-host-release", "plan-template-release", "--copier-cli")
