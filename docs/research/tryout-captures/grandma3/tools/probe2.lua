local out = io.open("/Users/aernout/dev/CMDMX/.claude/worktrees/letting-go-seen-grandma3-963cf5/tryout-captures/grandma3/tools/probe2.log","w")
local function w(...) local t={...}; for i=1,select('#',...) do t[i]=tostring(t[i]) end; out:write(table.concat(t,"\t"),"\n"); out:flush() end
w("GetDMXValue 1..4", GetDMXValue(1,1,true), GetDMXValue(2,1,true), GetDMXValue(3,1,true), GetDMXValue(4,1,true))
local function dump(name,v,depth)
  if type(v)=="table" then for k,x in pairs(v) do if depth>0 then dump(name.."."..tostring(k),x,depth-1) else w(name.."."..tostring(k),x) end end else w(name,v) end
end
w("GetDMXUniverse", GetDMXUniverse(1,true))
local sf = GetSubfixtureCount and GetSubfixtureCount(); w("subfixtures", sf, "rt", GetRTChannelCount(), "ui", GetUIChannelCount())
for i=0,GetRTChannelCount()+1 do local ok,t = pcall(GetRTChannel,i); if ok and t then dump("rt"..i,t,1) end end
for i=0,GetUIChannelCount()+1 do local ok,t = pcall(GetUIChannel,i); if ok and t then dump("ui"..i,t,2) end end
for k,v in pairs(_G) do if type(v)=="function" and (k:find("DMX") or k:find("Output") or k:find("Value") or k:find("Channel") or k:find("Attribute")) then w("fn",k) end end
w("done"); out:close()
