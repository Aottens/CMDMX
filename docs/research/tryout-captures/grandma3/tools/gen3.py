exec(open('gen2.py').read().split("hand=")[0])
reset=[r for r in reset]
mk('6a','6a',30,reset+[(11,'Go+ Sequence 1'),(11.2,'Go+ Sequence 6'),(17,'Off Sequence 6')])
mk('6b','6b',31,reset+[(11,'Go+ Sequence 1'),(11.2,'Go+ Sequence 7'),(19.18,'Off Sequence 7')])
mk('7b','7b',28,reset+[(11,'Go+ Sequence 8'),(14,'Off Sequence 8')])
mk('7c','7c',31,reset+[(11,'Go+ Sequence 8'),(14,'Off Sequence 8'),(17,'Fixture 10.1.3 At 50'),(28,'ClearAll')])
