# Na een sprong klopt het licht: CMDMX doet dit goed, één uitzondering kan weg
Korte versie voor de eigenaar, 2-1-2027. Het volledige rapport staat in `console-comparison-jumps.md`. Er is niets aan CMDMX veranderd.

## Het advies
**Laat de sprong zoals hij is, haal één uitzondering weg, en beloof alleen wat iemand ziet: na een sprong staan de juiste looks aan, en als de fades klaar zijn, klopt de helderheid.**

- **Springen in een cuelijst** doet CMDMX net als grandMA3 en MagicQ: de hele stand van de cue, in de tijd van die cue.
- **Springen op een tijdlijn** doet CMDMX beter dan alle drie. Je sleept naar het refrein en het licht van het refrein staat er meteen. Bij grandMA3 en Eos gebeurt er dan niets tot het volgende moment op de tijdlijn.
- **Eén ding gaat fout.** Twee looks houden een lamp donker, en de ene neemt het over van de andere. Met de hand blijft de lamp donker. Komt er een tijdlijn bij, dan licht hij op, tot twee derde of even helemaal vol.
- **De oorzaak is een uitzondering in onze regels:** een look die je met de hand aanzet, telt niet mee op de tijdlijn. Geen van de andere drie maakt dat verschil.
- **Het kan simpel.** In een losse kopie bleef de lamp in alle gevallen donker, met zo'n 30 regels code. Van de 2581 tests van de kern slagen er 2579. De andere twee vallen over een klein verschil midden in een fade, dat we niet meer beloven.

## Hoe de tafels het doen
| | grandMA3 | MagicQ | Eos | CMDMX |
|---|---|---|---|---|
| Sprong in een cuelijst | hele stand, tijd van de cue | hele stand, tijd van de cue | hele stand, altijd 5 s | hele stand, tijd van de cue |
| Sprong op een lopende tijdlijn | niets tot het volgende moment | gepasseerde looks starten, fades vanaf 0 | niets tot het volgende moment | meteen het juiste licht |
| Donkere look lost donkere look af | lamp licht op, met hand en tijdlijn gelijk | blijft donker, gelijk | blijft donker, gelijk (als de nieuwste wint) | met de hand donker, **met een tijdlijn licht hij op** |

## Jouw keuzes
**Jouw antwoord (2-1-2027):** ja op alle drie. Je vroeg waarom we de belofte niet helemaal verruimen; daarop is keuze 2 aangepast. De bouwstop is op 2-1-2027 opgeheven voor de stappen die hieruit komen.

**1. De uitzondering gaat weg: elke look op het podium telt mee.**
- Voorbeeld: je houdt het achterdoek met de hand donker en start de tijdlijn, die het ook donker houdt. Nu licht het doek een paar seconden op. Straks blijft het donker.
- Dit komt vóór v1. De release met de effecten wacht erop.

**2. De belofte wordt één zin:** na een sprong staan de juiste looks aan, en als de fades klaar zijn, klopt de helderheid.
- We beloofden dat het licht precies gelijk is aan doorspelen, ook midden in een fade. Dat hadden we aan niemand toegezegd, en geen andere tafel doet het.
- De sprong zelf blijft werken zoals nu. We stoppen alleen met verder verfijnen.

**3. De vijf open punten over sprongen gaan dicht als "bekend en goed genoeg".** Wat je daarmee accepteert:
- Een sprong in een druk nummer duurt 24 milliseconden in plaats van de 10 die we ons hadden voorgenomen.
- Heel soms klopt na een sprong de kleur of de stand van een lamp, een stukje LED-bar of een pixel map niet, tot de volgende look die goed zet. Dat is nu ook al zo.
- Bij het sluiten wordt nog nagekeken of geen van de vijf een verkeerde *helderheid* achterlaat, want die beloven we wel.

**Na v1:** zelf een tijd kiezen voor een sprong. Nu duurt springen naar een cue van 20 s ook 20 s, net als bij grandMA3 en MagicQ.

## Wat zo blijft
- Een look die je met de hand aanzette en die ook op de tijdlijn staat, volgt na een sprong de tijdlijn en kan dus uitgaan. Looks die niet op de tijdlijn staan, blijven van jou.
- Chases en effecten beginnen na een sprong bij hun begin. Effecten komen in onderdeel 3.

## Wat ik niet weet
- Waarom de lamp bij Eos in één van de zes proeven met loslaten in 0 s toch even oplichtte.
- Hoe Titan dit doet: daar heb ik alleen de handleiding van.
- Of pixel maps met deze oplossing ook altijd goed gaan: dat heb ik niet apart geprobeerd.
