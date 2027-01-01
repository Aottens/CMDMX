local out = io.open("/Users/aernout/dev/CMDMX/.claude/worktrees/letting-go-seen-grandma3-963cf5/tryout-captures/grandma3/tools/probe.log","w")
local function w(...) local t={...}; for i=1,select('#',...) do t[i]=tostring(t[i]) end; out:write(table.concat(t,"\t"),"\n"); out:flush() end
w("GetDMXValue 1..4", GetDMXValue(1,1,true), GetDMXValue(2,1,true), GetDMXValue(3,1,true), GetDMXValue(4,1,true))
w("GetDMXValue raw", GetDMXValue(1,1,false))
w("Time()", Time and Time())
local ok,s = pcall(require,"socket"); w("socket", ok, ok and s.gettime())
w("coroutine", coroutine.isyieldable and coroutine.isyieldable(), coroutine.running())
for i=1,3 do local k,e = pcall(coroutine.yield, 0.5); w("yield", k, e, ok and s.gettime()) end
w("done")
out:close()
