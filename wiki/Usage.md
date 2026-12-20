# Usage

Lower large, fridge-cold eggs into boiling water and keep a gentle boil. Run `egg-timer soft` (**6 min**), `egg-timer medium` (**8 min**) or `egg-timer hard` (**11 min**).

Type **p** then Enter to pause or resume, **r** then Enter to restart, and **q** then Enter to quit. When cooking finishes, transfer the eggs into ice water and type **c** then Enter for the separate **2 min ice bath**. An empty Enter acknowledges the alert. The terminal bell repeats until acknowledgment or phase change unless `--no-bell` is set.

`--plain`, redirected stdin, or redirected stdout disables interactive controls. In that mode, cooking completion exits the process; time the bath separately. Bell audibility depends on your terminal settings.
