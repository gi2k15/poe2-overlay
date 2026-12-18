from poe2route.copycheck import find_copies, words

CORPUS = {"wiki_act": "the player must make their way through the foul underground slums to the base"}


def test_words():
    assert words("Vá {area:A-b} já, 2x!") == ["vá", "a", "b", "já", "2x"]


def test_find_copies_hits_eight_words():
    hits = find_copies([("1/G5_2/0", "Siga: The player must make their way through the foul underground")], CORPUS)
    assert hits and hits[0][1] == "wiki_act"
    assert hits[0][0] == "1/G5_2/0"


def test_find_copies_ignores_seven_words():
    assert find_copies([("x", "the player must make their way through")], CORPUS) == []


def test_markup_does_not_hide_copy():
    assert find_copies([("x", "{area:the player must make} their way through the foul")], CORPUS)


def test_one_hit_per_where_and_doc():
    text = "the player must make their way through the foul underground slums"
    assert len(find_copies([("x", text)], CORPUS)) == 1
