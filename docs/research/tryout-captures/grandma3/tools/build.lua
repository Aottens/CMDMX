local out = io.open("/Users/aernout/dev/CMDMX/.claude/worktrees/letting-go-seen-grandma3-963cf5/tryout-captures/grandma3/tools/build.log","w")
local function c(s) local r = Cmd(s); out:write(s, "\t=> ", tostring(r), "\n"); out:flush() end
c('Off Sequence Thru')
c('Delete Sequence 9 /NoConfirmation')
c('ClearAll')
local looks = {
 {1,"Basis",{'Fixture 1 Thru 4 At 40'}, 0, 2},
 {2,"Vol",{'Fixture 1 Thru 2 At 100'}, 0, 10},
 {3,"Fel",{'Fixture 1 Thru 2 At 100'}, 4, 10},
 {4,"Zacht",{'Fixture 1 Thru 2 At 20'}, 2, 10},
 {5,"Donker",{'Fixture 1 Thru 2 At 0'}, 0, 10},
}
for _,l in ipairs(looks) do
  local n,name,set,fin,off = table.unpack(l)
  for _,s in ipairs(set) do c(s) end
  c('Store Sequence '..n..' Cue 1')
  c('ClearAll')
  c('Label Sequence '..n..' "'..name..'"')
  c('Set Sequence '..n..' Cue 1 Property "CueFade" '..fin)
  c('Set Sequence '..n..' Cue "OffCue" Property "CueInFade" '..off)
  c('Set Sequence '..n..' Cue "OffCue" Property "CueFade" '..off)
  c('Assign Sequence '..n..' At Page 1.'..(200+n))
end
c('Set Sequence 4 Property "Priority" "High"')
c('Set Sequence 5 Property "Priority" "High"')
out:close()
