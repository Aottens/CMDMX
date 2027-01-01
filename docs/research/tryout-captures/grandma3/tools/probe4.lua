local out = io.open("/Users/aernout/dev/CMDMX/.claude/worktrees/letting-go-seen-grandma3-963cf5/tryout-captures/grandma3/tools/probe4.log","w")
local function w(...) local t={...}; for i=1,select('#',...) do t[i]=tostring(t[i]) end; out:write(table.concat(t,"\t"),"\n"); out:flush() end
w("GetDMXValue 1..4", GetDMXValue(1,1,true), GetDMXValue(2,1,true), GetDMXValue(3,1,true), GetDMXValue(4,1,true))
local g = GetDisplayByIndex(1)
for _,i in ipairs({3,1,1,3,1,1,2,1}) do g = g:UIChildren()[i] end
w("cls", g:GetClass())
local function show(label, ...) local n=select('#',...); local t={label,n}; for i=1,n do local v=select(i,...); if type(v)=="table" then local p={}; for k,x in pairs(v) do p[#p+1]=tostring(k).."="..tostring(x) end; t[#t+1]="{"..table.concat(p,",").."}" else t[#t+1]=tostring(v) end end; w(table.unpack(t)) end
show("dims", pcall(function() return g:GridGetDimensions() end))
show("data", pcall(function() return g:GridGetData() end))
for r=0,6 do for c=0,8 do show("cell "..r.." "..c, pcall(function() return g:GridGetCellData({r=r,c=c}) end)) end end
w("done"); out:close()
