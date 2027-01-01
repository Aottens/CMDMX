local out = io.open("/Users/aernout/dev/CMDMX/.claude/worktrees/letting-go-seen-grandma3-963cf5/tryout-captures/grandma3/tools/settings.log","w")
local function w(...) local t={...}; for i=1,select('#',...) do t[i]=tostring(t[i]) end; out:write(table.concat(t,"\t"),"\n") end
local seqs = DataPool().Sequences
for _,s in ipairs(seqs:Children()) do
  w("SEQ", s.no, s.name)
  for _,p in ipairs({"Priority","AutoStop","SoftLTP","OffWhenOverridden","AutoStart","PlaybackMaster","SwapProtect","KillProtect","ReleaseFirstStep","AutoStomp","AutoFix"}) do
    local ok,v = pcall(function() return s:Get(p, Enums.Roles.Display) end); w("  ",p, ok and v or "?")
  end
  for i,cue in ipairs(s:Children()) do
    w("  CUE", cue.name, cue.no)
    for _,part in ipairs(cue:Children()) do
      local t = {"    part"}
      for _,p in ipairs({"CueInFade","CueOutFade","CueFade","CueInDelay","CueOutDelay"}) do local ok,v=pcall(function() return part:Get(p, Enums.Roles.Display) end); t[#t+1]=p.."="..tostring(ok and v) end
      w(table.unpack(t))
    end
  end
end
local s1 = seqs:Children()[1]
if s1 then w("--props of sequence 1"); for i=0,s1:PropertyCount()-1 do local n=s1:PropertyName(i); local ok,v=pcall(function() return s1:Get(n, Enums.Roles.Display) end); w("  ",n, ok and v) end end
out:close()
