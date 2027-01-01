local f=io.open("/Users/aernout/dev/CMDMX/.claude/worktrees/letting-go-seen-grandma3-963cf5/tryout-captures/grandma3/tools/pt.log","a")
local m=Root().ShowData.Masters.Grand:Children()[8]
local function rd(tag)
  local a,b,c="?","?","?"
  pcall(function() a=tostring(m:GetFader({token="FaderMaster"})) end)
  pcall(function() b=tostring(m:GetFaderText({token="FaderMaster"})) end)
  f:write(tag.." fader="..a.." text="..b.."\n")
end
rd("before")
f:write("At "..tostring(Cmd("Master 2.8 At 100")).."\n")
coroutine.yield(0.5); rd("after At 100")
f:close()
