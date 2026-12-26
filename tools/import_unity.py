"""Import content from the preserved Unity checkout without changing its files."""
import json
import pathlib
import re
import shutil
import sys

project = pathlib.Path(__file__).resolve().parents[1]
source = pathlib.Path(sys.argv[1]).resolve() if len(sys.argv) > 1 else project.parent / "BullaWarfare-Unity"
assets = source / "Assets"
output = project / "assets"
fields = {
    "moveName": "name", "moveDesc": "description", "moveMessage": "message",
    "missMessage": "miss_message", "accuracy": "accuracy", "damage": "damage",
    "trueDamage": "true_damage", "selfHealAmount": "heal", "oppHealAmount": "opp_heal",
    "selfAttackChange": "self_attack", "selfDefenseChange": "self_defense",
    "oppAttackChange": "opp_attack", "oppDefenseChange": "opp_defense",
    "flinch": "flinch", "recoil": "recoil",
    "isCooldown": "recharge", "isDamaging": "damaging",
    "isHealingMove": "healing", "isStatChange": "stat_change",
}
roster = []
copies = {}
sprite_guids = {}
for path in (assets / "Sprites").rglob("*.png.meta"):
    guid = re.search(r"guid: (\w+)", path.read_text())[1]
    sprite_guids[guid] = pathlib.Path(str(path)[:-5])
classes = ["Sohom", "Ravi", "Manas", "Harsh", "Arya", "Khush", "Aditi", "Sarv", "Daksh", "Aarav", "Hima", "Vrush", "Mrman"]
for name in classes:
    code = (assets / "Scripts/Movesets" / (name + ".cs")).read_text(encoding="utf-8-sig")
    prefab = (assets / "Resources/Prefabs/Characters" / (("Himanshu" if name == "Hima" else name) + ".prefab")).read_text()
    def scalar(key):
        match = re.search(r"^  " + key + r": *(.*)$", prefab, re.M)
        if match is None:
            raise ValueError("Missing prefab field: " + name + "/" + key)
        return match[1].strip()
    def number(key):
        return int(scalar(key))
    moves = []
    for block in re.findall(r"new Move\(\)\s*{(.*?)}", code, re.S):
        values = {}
        for key, value in re.findall(r'(\w+)\s*=\s*("(?:\\.|[^"\\])*"|-?\d+(?:\.\d+)?f?|true|false)', block):
            if key in fields:
                values[fields[key]] = json.loads(value.removesuffix("f"))
        moves.append(values)
    if len(moves) != 4:
        raise ValueError("Expected four moves: " + name)
    # Preserve the literal probabilities and messages in each Initialize method.
    init = code.split("public static void Initialize()", 1)[1]
    if name in ["Hima", "Mrman", "Sarv", "Vrush"]:
        index = 2 if name == "Hima" else 3
        move = moves[index]
        base = json.loads(re.search(r'moves\[\d\].moveMessage = ("(?:\\.|[^"\\])*")', init)[1])
        fragments = [json.loads(s) for s in re.findall(r'moveMessage \+= ("(?:\\.|[^"\\])*")', init)]
        if name == "Hima":
            variants = [(75, {"heal": 20}, fragments[0]), (25, {"opp_heal": 15}, fragments[1])]
        elif name == "Mrman":
            variants = [(20 if i < 4 else 19, {"damage": (i+2)*25}, fragment) for i, fragment in enumerate(fragments)]
        elif name == "Sarv":
            variants = [(50, {"opp_defense": -1}, fragments[0]), (49, {}, "")]
        else:
            variants = [(17, {"opp_defense": -1}, fragments[0]), (17, {"opp_attack": -1}, fragments[1]), (17, {"flinch": 100}, fragments[2]), (48, {}, fragments[3])]
        move["outcomes"] = []
        for weight, changes, fragment in variants:
            effect = {k: move.get(k, 0) for k in ["damage", "heal", "opp_heal", "opp_attack", "opp_defense", "flinch"]}
            effect.update(changes)
            effect.update(weight=weight, message=base + fragment)
            move["outcomes"].append(effect)
    match = re.search(r"^  cooldownMessage: *(.*?)(?=\n  \w+:)", prefab, re.M | re.S)
    cooldown = " ".join(match[1].split()) if match else ""
    if cooldown.startswith('"'):
        cooldown = json.loads(cooldown.replace(r"\_", r"\u00a0"))
    guid = re.search(r"m_Sprite: \{fileID: \d+, guid: (\w+)", prefab)[1]
    sprite = sprite_guids[guid]
    path = "assets/characters/" + sprite.name
    copies[path] = sprite
    roster.append(dict(name=scalar("unitName"), max_hp=number("maxHP"), attack=number("attack"),
                       defense=number("defense"), base_accuracy=number("baseAccuracy"),
                       sprite=path, cooldown_message=cooldown, moves=moves))
# The port renames some characters and rewrites some text; keep it over the Unity wording.
kept = {c["sprite"]: c for c in json.loads((output / "characters.json").read_text())}
for character in roster:
    port = kept[character["sprite"]]
    character["name"] = port["name"]
    for move, edited in zip(character["moves"], port["moves"]):
        for key in ["name", "description", "message", "miss_message"]:
            if key in edited:
                move[key] = edited[key]
        for outcome, edited_outcome in zip(move.get("outcomes", []), edited.get("outcomes", [])):
            outcome["message"] = edited_outcome["message"]
for path in (assets / "Sprites/UI").rglob("*.png"):
    copies["assets/ui/" + str(path.relative_to(assets / "Sprites/UI"))] = path
# The other Unity fonts may not be redistributed, or are unused.
copies["assets/fonts/Gumball.TTF"] = assets / "Fonts/Gumball.TTF"
for destination, original in copies.items():
    target = project / destination
    target.parent.mkdir(parents=True, exist_ok=True)
    shutil.copyfile(original, target)
(output / "characters.json").write_text(json.dumps(roster, ensure_ascii=False, indent=2) + "\n")
textures = [(p, s) for p, s in copies.items() if p.endswith(".png")]
module = "// Generated by tools/import_unity.py from the Unity reference.\n"
module += "pub const TEXTURES: &[(&str, &[u8])] = &[\n"
module += "".join('    (' + json.dumps(p) + ', include_bytes!("../' + p + '")),\n' for p, _ in textures)
module += "];\n"
(project / "src/assets.rs").write_text(module)
print(f"Imported {len(roster)} characters, {sum(len(c['moves']) for c in roster)} moves, and {len(textures)} PNG assets.")
