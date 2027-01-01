-- Runs one timed try-out: issues commands at set times, shows a clock in a progress bar, logs command times.
local BASE = "/Users/aernout/dev/CMDMX/.claude/worktrees/letting-go-seen-grandma3-963cf5/tryout-captures/grandma3/"
local socket = require("socket")
function T(name, dir, dur, steps)
  local log = io.open(BASE .. dir .. "/" .. name .. "-commands.csv", "w")
  log:write("t_rel_s,epoch_s,command\n")
  local h = StartProgress(name)
  local t0 = socket.gettime()
  local i = 1
  while true do
    local t = socket.gettime() - t0
    while steps[i] and t >= steps[i][1] do
      Cmd(steps[i][2])
      local now = socket.gettime()
      log:write(string.format("%.2f,%.3f,\"%s\"\n", now - t0, now, steps[i][2]:gsub('"', "'")))
      log:flush()
      i = i + 1
    end
    local last = steps[i - 1] and (steps[i - 1][2] .. " @" .. string.format("%.1f", steps[i - 1][1])) or "-"
    SetProgressText(h, string.format("t=%06.2f  %s", t, last))
    if t > dur then break end
    coroutine.yield(0.05)
  end
  StopProgress(h)
  log:close()
end
