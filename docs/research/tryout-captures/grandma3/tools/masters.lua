local f=io.open("/Users/aernout/dev/CMDMX/.claude/worktrees/letting-go-seen-grandma3-963cf5/tryout-captures/grandma3/tools/masters.log","w")
local function walk(o,d)
  if not o or d>2 then return end
  for i,c in ipairs(o:Children()) do
    local v=""
    pcall(function() v=tostring(c:GetFader({token="FaderMaster"})) end)
    f:write(string.rep("  ",d)..tostring(i).." "..tostring(c.name).." ["..tostring(c:ToAddr()).."] fader="..v.."\n")
    walk(c,d+1)
  end
end
walk(Root().ShowData.Masters,0)
f:close()
