local out = io.open("/Users/aernout/dev/CMDMX/.claude/worktrees/letting-go-seen-grandma3-963cf5/tryout-captures/grandma3/tools/probe5.log","w")
local function w(...) local t={...}; for i=1,select('#',...) do t[i]=tostring(t[i]) end; out:write(table.concat(t,"\t"),"\n"); out:flush() end
w("GetDMXValue 1..4", GetDMXValue(1,1,true), GetDMXValue(2,1,true), GetDMXValue(3,1,true), GetDMXValue(4,1,true))
local g = GetDisplayByIndex(1)
for _,i in ipairs({3,1,1,3,1,1,2,1}) do g = g:UIChildren()[i] end
local function walk(o,path,depth)
  if depth>8 then return end
  local ok,cls = pcall(function() return o:GetClass() end)
  local ok2,t = pcall(function() return o.text end)
  if ok and ok2 and t and t~="" then local _,r=pcall(function() return o.absrect end); w("T",path,cls,t, type(r)=="table" and (r.x..","..r.y) or "") end
  local ok3,kids = pcall(function() return o:UIChildren() end)
  if ok3 and kids then for i,k in ipairs(kids) do walk(k,path.."."..i,depth+1) end end
end
walk(g,"fs",0)
local d = g:GridGetData()
w("data class", d:GetClass(), #d:Children())
for i,k in ipairs(d:Children()) do w("child", i, k:GetClass(), k.name) end
for r=2,3 do for c=4,40 do local t=g:GridGetCellData({r=r,c=c}); if t then w("cell",r,c,t.text) end end end
for _,k in ipairs({"GridGetBase","GridGetSelectedCells","GridGetParentRowId"}) do w(k, type(g[k])) end
w("done"); out:close()
