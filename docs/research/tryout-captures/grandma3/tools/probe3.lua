local out = io.open("/Users/aernout/dev/CMDMX/.claude/worktrees/letting-go-seen-grandma3-963cf5/tryout-captures/grandma3/tools/probe3.log","w")
local function w(...) local t={...}; for i=1,select('#',...) do t[i]=tostring(t[i]) end; out:write(table.concat(t,"\t"),"\n"); out:flush() end
w("GetDMXValue 1..4", GetDMXValue(1,1,true), GetDMXValue(2,1,true), GetDMXValue(3,1,true), GetDMXValue(4,1,true))
local n=0
local function walk(o,path,depth)
  if not o or depth>14 then return end
  local ok,cls = pcall(function() return o:GetClass() end); if not ok then return end
  local name = o.name
  if cls:find("Grid") or (name and tostring(name):find("Fixture")) then w("OBJ",path,cls,name) end
  if cls:find("Grid") and not cls:find("Scroll") then
    local ok2,d = pcall(function() return o:GridGetDimensions() end)
    w(" dims",ok2, ok2 and type(d)=="table" and (tostring(d.r).."x"..tostring(d.c)) or tostring(d))
    if ok2 and type(d)=="table" and (d.r or 0)<60 then
      for r=1,d.r do for c=1,d.c do
        local ok3,cell = pcall(function() return o:GridGetCellData({r=r,c=c}) end)
        if ok3 and type(cell)=="table" and cell.text and cell.text~="" then w("  cell",r,c,cell.text) elseif not ok3 and r==1 and c==1 then w("  err",cell) end
      end end
    end
  end
  local ok4,kids = pcall(function() return o:UIChildren() end)
  if ok4 and kids then for i,k in ipairs(kids) do walk(k,path.."."..i,depth+1) end end
end
walk(GetDisplayByIndex(1),"d",0)
w("done"); out:close()
