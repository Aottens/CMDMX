# Effecten: in de basis goed, twee regels bij een Go moeten anders
Korte versie voor de eigenaar, 2-1-2027. Het volledige rapport staat in `console-comparison-effects.md`. Er is niets aan CMDMX veranderd.

## Het advies
**Laat effecten zoals ze zijn, en zet voor de overgang bij een Go twee gewone regels neer: een niveau in een latere cue stopt de golf, en een Go gaat in één keer van het licht dat er staat naar het licht dat de cue vraagt.**

Met een *golf* bedoel ik hier een dimmer-effect dat over de lampen loopt.

- **De basis klopt.** Van twee bewegingen zie je alleen de nieuwste, effecten worden nooit vanzelf opgeteld, en een cue die niets over een effect zegt, laat het doorlopen. Dat doen grandMA3, MagicQ en Eos ook.
- **Eén ding gaat echt fout: je krijgt niet terug wat je opnam.** Je hebt een golf lopen, zet de lampen op 50 %, ziet ze stilstaan en neemt dat op als volgende cue. Speel je de lijst af, dan loopt de golf gewoon door. Die 50 % zie je nooit.
- **En de overgang van golf naar niveau zakt in.** Onderweg van een golf rond 50 % naar stilstaand 50 % wordt het licht eerst zwakker. Met fade in 4 seconden en fade out 0 gaan alle lampen bij de Go zelfs even helemaal uit.
- **De eerste regel is klein en zeker.** In een losse kopie kostte hij 8 regels code. Van de 2577 tests van de kern faalt er één, en die rekent de oude regel na.
- **De tweede regel werkt voor één cuelijst.** In 2000 willekeurige cuelijsten die steeds 50 % moesten geven, zakte het licht eerst in 1094 lijsten in, daarna nog in 29. Bijna donker werd het in 272 lijsten, daarna in geen enkele.
- **Maar hij is nog niet af.** Ligt er een tweede look op dezelfde lamp, dan maakte mijn proefversie het licht soms te donker, met een sprongetje aan het eind. Dat was in 3 van de 200 willekeurige shows zo. Ook gaf springen in een tijdlijn soms ander licht dan afspelen. Ik weet dus niet hoeveel
  werk de echte bouw is.

**De belofte in één zin:** een cuelijst speelt terug wat je zag toen je hem opnam, en een Go brengt je daar zonder dat het podium onderweg donker wordt of oplicht.

## Hoe de tafels het doen
| | grandMA3 | MagicQ | Eos | CMDMX |
|---|---|---|---|---|
| Golf, dan een cue met een gewoon niveau | golf stopt | golf loopt door, maar schuift mee met het niveau | golf stopt, als je de cue live opneemt | **golf loopt door, niveau is onzichtbaar** |
| Zakt het licht onderweg in? | nee | nee | bij één soort golf wel | **ja, en soms helemaal donker** |
| Twee golven op dezelfde lampen | nieuwste | nieuwste | hoogste of nieuwste, per fader in te stellen | hoogste |
| Golf en een niveau van een andere playback | niveau wint | golf bovenop het niveau | hoogste of nieuwste, per fader in te stellen | hoogste |
| Go terwijl de golf nog opkomt | groeit eerst nog door | niet geprobeerd met een cue die hem stopt | wordt alleen kleiner | groeit eerst nog door |
| Tweede beweging, bijvoorbeeld op Pan | nieuwste | nieuwste | nieuwste | nieuwste |

## Jouw keuzes
**Jouw antwoord (2-1-2027):** je neemt het advies over bij alle drie. Een niveau in een latere cue stopt de golf, en een Go gaat in één keer van wat er staat naar wat de cue vraagt; die twee horen bij elkaar en komen vóór v1. Lukt de tweede niet zonder uitzonderingen, dan stopt de bouw en beslis jij opnieuw. De zes kleine punten gaan dicht. De bouwstop is op 2-1-2027 opgeheven voor de stappen die hieruit komen.

**1. Stopt een gewoon niveau in een latere cue de golf?**
- Voorbeeld: cue 1 is een golf voor het refrein, cue 2 is rustig licht op 50 % voor het couplet. Nu blijft de golf in het couplet lopen, tenzij je cue 2 op *Block* zet. Straks staat het licht stil, zoals je het opnam.
- grandMA3 doet het zo, en Eos ook als je live opneemt. MagicQ niet, en volgens de handleiding Titan ook niet.
- Bewegingen gaan gewoon door rond de nieuwe plek. Wil je dat een golf wel doorloopt, dan neem je hem in cue 2 mee op.
- Let op: in een bestaande show kan hierdoor een golf stoppen die nu doorloopt. In de shows die ik hier kon bekijken komt dat niet voor. De show op de Mac in de kerk heb ik niet gezien.
- Mijn advies: ja, vóór v1.

**2. Wordt het één regel: een Go gaat van wat er staat naar wat de cue vraagt?**
- Voorbeeld: van die golf naar het rustige licht blijft het podium even helder, en het wordt nooit donker.
- Twee dingen die je op 30 december al koos, kunnen hierin mee: een effect dat nog opkomt groeit na een Go niet door, en van de ene dip naar de andere blijft het licht gelijk. De eerste heb ik geprobeerd en die werkt; de tweede niet. Kosten ze toch extra werk, dan laat ik ze vallen, want grandMA3 laat zo'n effect ook doorgroeien.
- Wat je ervoor inlevert: neemt een niveau het over van een golf, dan telt voor allebei de fade in van de cue. De golf langzamer laten uitlopen dan het niveau opkomt, kan dan niet meer.
- Mijn advies: ja, samen met keuze 1 en vóór v1, met een grens: lukt het niet zonder uitzonderingen, dan stopt de bouw en kom ik bij je terug. De release met de effecten wachtte hier al op.

**3. Mogen zes kleine open punten dicht als "bekend en goed genoeg"?** Het gaat om FIX-297, 298, 304, 306, 308 en 309.
- Wat je daarmee accepteert: heel soms maakt een beweging of effect een sprongetje. Bijvoorbeeld als je een cue bewerkt terwijl hij net opkomt, of als je een look opnieuw start terwijl hij nog aan het uitgaan is.
- Ze zijn gevonden met willekeurige shows en door code te lezen, nooit in een echte show. Twee ervan zijn nooit gemeten.
- Mijn advies: ja. Heeft iemand er last van, dan kijken we opnieuw.

**Na v1:** een beweging in een cue met een wachttijd en zonder fade springt nu al bij de Go naar zijn beginplek (FIX-293). FIX-251 stond hier eerst ook, maar dat punt verdwijnt al met de bouw uit onderdeel 1.

## Wat zo blijft
- Twee golven op dezelfde lampen: je ziet de hoogste. De andere tafels zijn het hier niet eens, en bij ons werkt elke dimmer zo.
- De fader op de helft maakt een golf half zo fel en half zo groot, net als bij grandMA3 en MagicQ.
- Een beweging met de fader op de helft laat de helft van de beweging eronder staan. Dat koos je op 31 december.

## Wat ik niet weet
- Hoe Titan dit doet: daar heb ik alleen de handleiding van.
- Of grandMA3 en MagicQ ook donker worden bij fade in 4 en fade out 0: dat heb ik alleen in Eos geprobeerd.
- Met meerdere cuelijsten tegelijk op dezelfde lampen kan het licht nog steeds even inzakken. Dat doet het nu ook, en deze regels lossen dat niet op.
