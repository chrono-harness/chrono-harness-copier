"""Run the installed release publish command."""
import os


if __name__ == "__main__":
    os.execlp("chrono-host-release", "chrono-host-release", "publish-template-release", "--copier-cli")
