# Licht loslaten: het kan met één regel
Korte versie voor de eigenaar, 31-12-2026. Het volledige rapport met alle metingen staat in `letting-go-simple.md`. Er is niets aan CMDMX veranderd.

## Het advies
**Bouw niet verder op PR 679. Bouw het loslaten opnieuw vanuit één regel, op de huidige versie: een look die je loslaat doet precies wat hij zou doen als je zijn
fader zelf rustig dichtschuift. Verder onthoudt de tafel niets.** Er verdwijnt geen functie: loslaten, groepen, Clear met een tijd, Blind en effecten
blijven allemaal.

Waarom:
- **Het springt bijna niet meer.** In 3000 willekeurige shows per soort springt het licht zonder dat iemand daarom vroeg: in de huidige versie in 456 tot
  1236 shows, in PR 679 in 16 tot 400, met alleen die ene regel in 2 tot 17. Die laatste paar komen niet van het loslaten zelf maar van twee bestaande
  aan/uit-regels van effecten; draaien die mee, dan blijven er 0 tot 3 over.
- **Het doet wat andere tafels doen.** In bijna elke proef gaf die ene regel hetzelfde als grandMA3, Eos of MagicQ op hun eigen scherm lieten zien.
- **De twee fouten die nog open stonden zitten precies in de twee extra beloftes** die PR 679 bovenop die regel doet. Zonder die beloftes springen hun
  voorbeelden niet meer.
- De huidige versie springt in de gewoonste situatie: laat je een gedimde look met voorrang los boven een basislook, dan gaat de lamp eerst bijna uit en
  springt dan naar de basislook.

Waarom niet PR 679 als basis: zijn code is gebouwd rond de twee extra beloftes. De ene regel heeft die niet nodig, en binnenkomen werkt in de huidige
versie al volgens dezelfde regel, andersom. Van PR 679 gaan alleen de tests en de willekeurige shows mee, als meetlat.

**Jouw antwoord (31-12-2026):** bouwen op dit onderzoek, niet op de eerdere keuzes. Dus bij alle drie de keuzes hieronder geldt de ene regel, en de twee
keuzes van 30 december vervallen.

## Wat je anders gaat zien: drie keuzes
Bij elke keuze kost de andere mogelijkheid een extra regel. Daar kwamen de fouten van de afgelopen weken vandaan.

**1. Een donkere look bovenop een volle look, samen losgelaten.**
Voorbeeld: een blackout-look met voorrang staat aan boven een volle look, het toneel is donker, en je laat alles in één keer los met 10 seconden.
- Met de ene regel: het licht komt zacht op tot ongeveer een kwart en zakt weer weg. Heeft de blackout-look tijd 0, dan flitst de volle look op en dooft in
  zijn eigen tijd uit.
- In PR 679, jouw keuze van 30 december: het blijft donker.
- Andere tafels: precies tegelijk loslaten is niet geprobeerd. Met vijf seconden ertussen laten alle drie het verborgen licht opkomen.
- Wat donker houden kost: de regel waar één van de twee open fouten in zit. Bijwerking: pak je tijdens een fade een lamp met de hand en laat je hem weer
  los, dan blijft hij donker. Bij alle drie de tafels en in de huidige versie gaat hij terug de fade in.
- Mijn advies: begin met de ene regel en laat eerst die ene proef op de drie tafels doen. Blijven zij donker, dan moet jouw keuze erbij.

**2. Een LED-bar met één dimmer, met een cel die gedimd of uit is.**
Voorbeeld: de bar staat vol, cel 1 op 20 %, en je laat de look los met 10 seconden.
- Met de ene regel: cel 1 wordt eerst iets feller, tot 31 %, en dooft dan. Een cel die uit stond gloeit op tot ongeveer een kwart.
- In PR 679, jouw keuze van 30 december: de cel dooft gelijkmatig mee.
- Andere tafels: Eos dooft gelijkmatig. De getallen van grandMA3 wijzen op opgloeien; het licht zelf is daar niet afgelezen. De bar in MagicQ heeft per cel
  een eigen dimmer en zegt hier niets over.
- Wat gelijkmatig kost: de uitzondering waar de andere open fout in zit.
- Mijn advies: begin met de ene regel en los de cel daarna bij de bron op, door elke cel als een eigen lamp te behandelen; dat plan lag er al. Dan dooft
  hij gelijkmatig zonder uitzondering (beredeneerd, niet getest).

**3. Een effect loslaten op zijn donkere moment, samen met zijn look.**
Voorbeeld: een volle look met een dimmergolf, losgelaten op het moment dat de lamp net uit is.
- Met de ene regel: de lamp komt nog op, tot 75 %, en dooft golvend uit.
- In PR 679: het licht gaat alleen nog omlaag.
- Andere tafels: alle drie komen nog op. grandMA3 ging van 0 naar 91.
- Mijn advies: de ene regel. Zo doen ze het allemaal.

## Wat ik verder vond
- **Eén fout in het eenvoudige ontwerp zelf.** Zet je met de hand één cel, wis je die met een tijd, en pak je binnen die tijd de hele lamp met de hand,
  dan volgt die ene cel pas als de oude wistijd om is. Het komt zelden voor en is niet weggewerkt.
- **De effecten-release** zou ik niet uitbrengen vanaf de huidige versie. Die zit halverwege een verbouwing en springt bij loslaten vaker dan daarvoor. Hij
  kan uit zodra het loslaten met die ene regel erin zit.

## Wat niet getest is
- Het eenvoudige ontwerp is een rekenmodel, niet in de engine gebouwd. Hoe klein de code echt wordt weet ik dus niet.
- Alles is afgelezen van schermen en uit het model, niet van echte lampen. Titan is niet geprobeerd.
- Kleur, beweging, Swop, Flash, chases en de tijdlijn zitten niet in het model.
- De proef van keuze 1 is op geen van de drie tafels gedaan.

De proefresultaten van de drie programma's staan op een eigen lokale tak, nog niet bij dit werk gevoegd. Bouwen is jouw beslissing.
