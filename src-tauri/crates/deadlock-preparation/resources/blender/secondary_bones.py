"""Preserve reviewed physics-bound branches as ordinary bones, without simulation."""
import hashlib
import math
import re
import numpy as np
from exact_bind import _local_matrix, _quaternion
from refusals import Refused

POLICY = 'preserve-source-physics-bones-v1'
BINDING_POLICY = 'verified-rigid-body-bone-binding-v1'
PREFIX = 'dmb_secondary_'
MAX_BONES = 512
# The most moving-part bones one preparation keeps, all kept groups together
# (MAX_BONES bounds the walk along one chain). The same number is
# MAX_KEPT_BONES in secondary_bones.rs and src/preparation/secondary-bones.ts.
MAX_KEPT_BONES = 1024
# The most kept groups automatic motion moves. The conversion keeps more (kept
# bones without automatic motion have no such limit); Prepare model's review and
# Analyze check it. The same number is MAX_KEPT_GROUPS in secondary_bones.rs and
# src/preparation/secondary-bones.ts.
MAX_KEPT_GROUPS = 1024
# The chest anchor of cloak_rules.rs (switched on; keep equal to its SWITCHES
# and to src/preparation/secondary-bones.ts CHEST_ANCHOR). A group whose root
# lies in the upper half of the upper arm (CHEST_SHOULDER_SHARE), hangs within
# CHEST_HANG_DEGREES of straight down and reaches below that side's hand is
# carried by the chest instead of the arm.
CHEST_ANCHOR = True
CHEST_HANG_DEGREES = 30.0
CHEST_SHOULDER_SHARE = 0.5
# The wider detection for models without physics data (wider_detection.rs;
# switched on; keep equal to its SWITCH and to src/preparation/secondary-bones.ts
# WIDER_DETECTION). With it on: unnamed pieces may also hang from the arm and leg
# joints (LIMB_LINES), with short side pieces (SIDE_PIECE_BONES, SIDE_PIECE_REACH)
# or as several chains from one shared joint; the words WIDER_HINTS name moving
# parts; and an unnamed breast pair may be a joint carrying several weighted bones,
# while bones named as collarbones (COLLARBONE_HINTS) and unnamed pairs above such
# a pair are never breasts. A piece on a hand or foot is never a finger or toe
# (digit_line): a bone of its line always named as one (DIGIT_HINTS: ASCII words
# as whole name parts or, from five letters on, anywhere, the others anywhere;
# PINYIN_DIGIT_HINTS ending name parts joined in a row), or an everyday word
# (EVERYDAY_DIGIT_HINTS, PINYIN_EVERYDAY_DIGIT_HINTS) among fingers named the
# same way (FINGER_NAME_HINTS), unless the line has a name of its own beside
# those fingers (own_piece_name). Same numbers as wider_detection.rs.
WIDER_DETECTION = True
WIDER_HINTS = ('coat', 'sleeve')
COLLARBONE_HINTS = ('clavicle', 'clav', 'collarbone', 'collar', '鎖骨', '锁骨')
SIDE_PIECE_BONES = 3
SIDE_PIECE_REACH = 0.2
LIMB_HANG_SHARE = 0.4
LIMB_GAP = 0.1
LIMB_TIP_GAP = 0.25
EXTREMITY_DEGREES = 30.0
DIGIT_HINTS = ('thumb', 'finger', 'pinky', 'pinkie', 'toe', 'toes', '指', '趾')
PINYIN_DIGIT_HINTS = ('muzhi', 'shizhi', 'zhongzhi', 'wumingzhi', 'xiaozhi', 'shouzhi', 'jiaozhi')
EVERYDAY_DIGIT_HINTS = ('index', 'middle', 'mid', 'ring', 'little')
FINGER_NAME_HINTS = ('thumb', 'index', 'middle', 'mid', 'ring', 'pinky', 'pinkie', 'little')
PINYIN_EVERYDAY_DIGIT_HINTS = ('zhi',)
# The limb role a piece hangs from, and the two role joints whose line is that limb.
LIMB_LINES = {role + side: (a + side, b + side) for side in ('_L', '_R') for role, a, b in (
    ('upperarm', 'upperarm', 'forearm'), ('forearm', 'forearm', 'hand'), ('hand', 'forearm', 'hand'),
    ('thigh', 'thigh', 'shin'), ('shin', 'shin', 'foot'), ('foot', 'shin', 'foot'))}
# Drape fans (wider_detection.rs DRAPE_FANS; switched on; keep equal to it and to
# src/preparation/secondary-bones.ts DRAPE_FANS): single weighted end joints hung
# side by side under a helper joint of a limb (drape_fans) are kept as one chain
# under the helper's other weighted child above them. Same numbers as wider_detection.rs.
DRAPE_FANS = True
FAN_JOINTS = 3
FAN_SPAN = 0.25
FAN_LINE = 0.15
FAN_OFF_LIMB = 0.5
# The kept-bones messages; the same text as secondary_bones.rs
# shared_bones_template, too_many_bones_template and KEPT_GROUP_SIZE.
LARGEST_NAMED = 5
KEPT_GROUP_SIZE = '{root} ({count})'
SHARED_KEPT_BONES = 'The moving parts {first} and {second} share bones, so they cannot both be kept. On the Moving parts tab, keep only one of them.'
TOO_MANY_KEPT_BONES = 'The kept moving parts have {total} bones, more than the limit of {limit}. The largest, with their bone counts: {largest}. On the Moving parts tab, leave some of them out until the total is {limit} or less; a part that is left out follows the body and stays still.'


def compiler_spelling(name):
    """The name as the model compiler writes it: every UTF-8 byte other than
    ASCII letters, digits and _ becomes _ (deadlock_skeleton aliases.rs)."""
    return ''.join(chr(b) if chr(b).isascii() and (chr(b).isalnum() or b == 95) else '_' for b in name.encode('utf-8'))


def distinct_name(name):
    """A kept bone whose plain name the compiler would merge with another's keeps
    its name and gets the first six hex digits of its name's SHA-256 (UTF-8)."""
    return PREFIX + name + '_' + hashlib.sha256(name.encode('utf-8')).hexdigest()[:6]


def exported_names(names):
    """The prepared names of kept moving-part bones: PREFIX and the source name,
    or distinct_name when the compiler would write two of them the same way
    (skirt panels such as 侧裙_0_0, 前裙_0_0 and 后裙_0_0). Keep in sync with
    secondary_bones.rs exported_names."""
    counts = {}
    for name in names:
        spelled = compiler_spelling(PREFIX + name)
        counts[spelled] = counts.get(spelled, 0) + 1
    return {n: distinct_name(n) if counts[compiler_spelling(PREFIX + n)] > 1 else PREFIX + n for n in names}


# Keep in sync with secondary_bones.rs (HINTS) and src/preparation/secondary-bones.ts.
HINTS = ('hair','ponytail','braid','ribbon','streamer','skirt','cloth','cape','tail',
         'robe','sash','scarf','shawl','mantle','cloak','tassel','veil',
         '髪','发','髮','尻尾','しっぽ','耳','リボン','裙','マント','スカート','スカーフ')


# Rigid head and body accessories. Hair and ear names do not make these move
# (hairpin, hair ornament, 髪飾り, ear ornament); other motion names such as
# ribbon or tassel still win. Keep in sync with secondary_bones.rs (RIGID_HINTS)
# and src/preparation/secondary-bones.ts.
RIGID_HINTS = ('halo','hat','cap','pin','pins','clip','clips','crown','tiara','circlet','horn','horns',
               'helmet','helm','glasses','goggles','goggle','spectacles','visor','mask','earring',
               'earrings','piercing','hairpin','hairclip','barrette','hairband','headband','ornament',
               'accessory','acc','飾','冠','帽','角','眼鏡','メガネ','輪')
# Breast bones move only when breast motion is turned on.
BREAST_HINTS = ('breast','bust','boob','pectoral','oppai','おっぱい','乳')
# Breast names in pinyin, spelled by whole name parts in a row (XiongBu.L,
# xiong_bu_l, Xiongbu_R; never inside another word). 乳房 (rufang) is a breast on
# its own; 胸 and 胸部 (xiong, xiongbu) also name the chest, so like 胸 they count
# only with a side, which must follow them directly (xiong_L_01, Xiongbu.R; not
# XiongMao_L) or come directly before them when they end the name (L_XiongBu,
# R_Xiong_Bu_01; not L_XiongMao, L_Xiong_Spine). Keep in sync with
# secondary_bones.rs and src/preparation/secondary-bones.ts.
PINYIN_BREAST_HINTS = ('rufang',)
PINYIN_SIDED_BREAST_HINTS = ('xiong', 'xiongbu')
SIDE_WORDS = ('l', 'r', 'left', 'right')
# A named breast bone may carry a larger branch (a base bone and a ring of
# surface bones): at most this many bones, all within NAMED_BREAST_REACH torso
# lengths of it, none named as another part. Same as secondary_bones.rs.
NAMED_BREAST_BONES = 24
NAMED_BREAST_REACH = 0.4
# Butt bones move only when butt motion is turned on (off by default). ASCII
# words match whole name parts (Butt_L, glute_r; not Button); 尻 also counts on
# its own, but never inside 尻尾 (tail). Keep in sync with secondary_bones.rs
# and src/preparation/secondary-bones.ts.
BUTT_HINTS = ('butt','buttock','buttocks','glute','glutes','gluteus','booty','bum','ass','pigu','tunbu',
              '臀','屁股','お尻','おしり','ケツ')
# The pinyin butt words also match as whole name parts in a row, so joined
# syllables count (PiGu_L, Tun_Bu_R; not PiGuan). Only these two: a run of the
# English words would find "bum" in XiongBu_M. Same as secondary_bones.rs.
PINYIN_BUTT_HINTS = ('pigu', 'tunbu')
# Charms and other small hanging pieces, matched without separators (Key_Chain
# is keychain). They move anywhere and override the rigid accessory words (a
# dangle earring moves). Keep in sync with secondary_bones.rs (CHARM_HINTS) and
# src/preparation/secondary-bones.ts.
CHARM_HINTS = ('charm','keychain','keyring','pendant','lanyard','dangle',
               'チャーム','キーホルダー','ペンダント','根付','挂件','掛件','吊坠','吊墜','挂坠','掛墜','吊饰','吊飾')
# Straps count as charms only when they hang from a gun bone.
GUN_STRAP_HINTS = ('strap','ストラップ')
# Moving gun parts (slide, magazine, trigger ...) are never charms.
GUN_PART_HINTS = ('slide','mag','magazine','clip','bullet','bullets','shell','shells','ammo','round','rounds','cartridge',
                  'casing','trigger','hammer','bolt','barrel','muzzle','cylinder','chamber','breech','sight','sights','scope',
                  'stock','grip','handle','safety','lever','pump','drum','receiver','rail','laser','silencer','suppressor',
                  'bayonet','blade','spring','guard','hopper','弾','弹','マガジン','スライド','トリガー','引き金','銃口','枪口')


def tokens(name):
    """Split on separators and camel case: HatBrim_L -> hat, brim, l."""
    out, word, previous_lower = [], '', False
    for c in name:
        if not c.isalnum():
            if word:
                out.append(word.lower())
            word, previous_lower = '', False
            continue
        if c.isupper() and previous_lower and word:
            out.append(word.lower())
            word = ''
        previous_lower = c.islower() or (c.isascii() and c.isdigit())
        word += c
    if word:
        out.append(word.lower())
    return [t for t in (t.rstrip('0123456789') for t in out) if t]


def rigid_named(name):
    words, n = tokens(name), name.lower()
    rigid = any((h in words or (len(h) >= 6 and h in n)) if h.isascii() else h in n for h in RIGID_HINTS)
    moving = any(h in n for h in HINTS if h not in ('hair','髪','发','髮','耳')) or charm_named(name)
    return rigid and not moving


def charm_named(name):
    n = ''.join(c for c in name.lower() if c.isalnum())
    return any(h in n for h in CHARM_HINTS)


def gun_part_named(name):
    words, n = tokens(name), name.lower()
    return any(h in words if h.isascii() else h in n for h in GUN_PART_HINTS)


def gun_marks(bone):
    """Bones of a gun candidate carry the candidate ids under 'weapon'."""
    marks = bone.get('weapon') if bone else None
    return [m for m in marks if isinstance(m, str)] if isinstance(marks, list) else []


def gun_charm(bone, byname, children, source_roles):
    """Charms on a gun: a chain hanging from a bone of a gun candidate. Two to
    four bones in one line whose tip hangs below their top by at least 40% of
    their length, without gun-part names; a strap on the gun qualifies in any shape."""
    roles = set(source_roles.values())
    parent = byname.get(bone.get('parent'))
    if parent is None or bone['name'] in roles or parent['name'] in roles or not gun_marks(parent):
        return False
    if any(h in bone['name'].lower() for h in GUN_STRAP_HINTS):
        return True
    distance = lambda a, b: math.sqrt(sum((a[k]-b[k])**2 for k in range(3)))
    chain, cursor = [bone], bone['name']
    while children.get(cursor):
        following = children[cursor]
        if len(following) != 1 or len(chain) > 4 or following[0] not in byname:
            return False
        cursor = following[0]
        chain.append(byname[cursor])
    path = sum(distance(a['position'], b['position']) for a, b in zip(chain, chain[1:]))
    return (2 <= len(chain) <= 4 and path > 1e-6
            and not any(b['name'] in roles or gun_part_named(b['name']) for b in chain)
            and chain[0]['position'][2] - chain[-1]['position'][2] >= 0.4*path)


def on_gun(root, bones, source_roles, gun):
    """Whether the moving part at root hangs from the gun candidate gun: a bone
    between the root and its body anchor belongs to that gun."""
    byname = {b['name']: b for b in bones}
    roles, steps = set(source_roles.values()), 0
    cursor = byname.get((byname.get(root) or {}).get('parent'))
    while cursor is not None:
        if cursor['name'] in roles or steps >= MAX_BONES:
            return False
        if gun in gun_marks(cursor):
            return True
        cursor, steps = byname.get(cursor.get('parent')), steps + 1
    return False


def named_secondary(name):
    """Named as a moving part (HINTS, ear, charm). Same as secondary_bones.rs named_secondary."""
    n = name.lower()
    return any(h in n for h in HINTS) or any(t in ('ear','ears') for t in re.split('[^a-z0-9]+', n)) or charm_named(name)


def wider_named(name):
    """Named as a moving part by the words of the wider detection (WIDER_HINTS,
    anywhere in the name). Same as secondary_bones.rs wider_named."""
    n = name.lower()
    return any(h in n for h in WIDER_HINTS)


def _ascii_lower(name):
    return ''.join(chr(ord(c) + 32) if 'A' <= c <= 'Z' else c for c in name)


def digit_words(name):
    """The name parts the finger and toe rule reads: ASCII letters and digits
    only (any other character separates), split on camel case, in lower case,
    without trailing digits. Same as secondary_bones.rs digit_words."""
    out, word, previous_lower = [], '', False
    for c in name:
        upper, lower, digit = 'A' <= c <= 'Z', 'a' <= c <= 'z', '0' <= c <= '9'
        if not (upper or lower or digit):
            if word:
                out.append(word)
            word, previous_lower = '', False
            continue
        if upper and previous_lower and word:
            out.append(word)
            word = ''
        previous_lower = lower or digit
        word += _ascii_lower(c)
    if word:
        out.append(word)
    return [t for t in (t.rstrip('0123456789') for t in out) if t]


def _digit_word(words, lower, hint):
    """The ASCII word hint in a name: a whole name part, or from five letters on anywhere."""
    return hint in words or (len(hint) >= 5 and hint in lower)


def digit_named(name):
    """Always named as a finger or a toe (DIGIT_HINTS, PINYIN_DIGIT_HINTS). Same
    as secondary_bones.rs digit_named."""
    words, lower = digit_words(name), _ascii_lower(name)
    return (any(_digit_word(words, lower, h) if h.isascii() else h in name for h in DIGIT_HINTS)
            or any(''.join(words[:j + 1]).endswith(h) for j in range(len(words)) for h in PINYIN_DIGIT_HINTS))


def finger_words(name):
    """The finger words (FINGER_NAME_HINTS) a name carries."""
    words, lower = digit_words(name), _ascii_lower(name)
    return {h for h in FINGER_NAME_HINTS if _digit_word(words, lower, h)}


def zhi_named(name):
    """A name part ends in the pinyin word PINYIN_EVERYDAY_DIGIT_HINTS."""
    return any(w.endswith(h) for w in digit_words(name) for h in PINYIN_EVERYDAY_DIGIT_HINTS)


def everyday_digit_named(name):
    """Named with an everyday word that also names a finger
    (EVERYDAY_DIGIT_HINTS, PINYIN_EVERYDAY_DIGIT_HINTS). Same as
    secondary_bones.rs everyday_digit_named."""
    return any(w in EVERYDAY_DIGIT_HINTS for w in finger_words(name)) or zhi_named(name)


def finger_frame(name):
    """The name parts of a bone named with finger words, without those words, in
    order: what the names of one hand's fingers have in common (LeftHandRing1
    and LeftHandIndex1: hand, left)."""
    return sorted(w for w in digit_words(name) if not any(w == h or (len(h) >= 5 and h in w) for h in FINGER_NAME_HINTS))


def own_piece_name(line, off):
    """Whether a line with everyday finger words is a piece with a name of its
    own after all: line are the names of its bones, off those of the other bones
    below the hand or foot. Every bone of the line with a finger word also has a
    name part (three letters or more: Ring_Chain, Middle_Tie) that no bone named
    after another finger has; and either the hand has no fingers by name (no
    digit_named bone, no two different finger words in names alike but for
    them), or each everyday word of the line already names one of the hand's
    fingers: another bone carries it in a name like that of a different finger
    (finger_frame). Same as secondary_bones.rs own_piece_name."""
    own = [(finger_words(n), finger_frame(n)) for n in line if finger_words(n)]
    others = [(finger_words(n), finger_frame(n)) for n in off if finger_words(n)]
    line_words = set().union(*(words for words, _ in own))
    taken = {part for words, frame in others if words - line_words for part in frame}
    if not all(any(len(part) >= 3 and part not in taken for part in frame) for _, frame in own):
        return False
    # The finger words of the bones named like a bone of a different finger.
    fingers = {w for words, frame in others if any(like == frame and more - words for more, like in others) for w in words}
    if not fingers and not any(digit_named(n) for n in off):
        return True
    return line_words <= fingers


def digit_line(chain, branch, extremity, children):
    """Whether the main line chain of the piece branch hanging from the hand or
    foot extremity is a finger or toe: a bone of the line is named as one
    (digit_named); or the line carries an everyday finger word
    (EVERYDAY_DIGIT_HINTS) and another bone below the hand or foot, off the
    line, carries a finger word the line does not (FINGER_NAME_HINTS), unless
    the line has a name of its own (own_piece_name); or a name part of the line ends in zhi (PINYIN_EVERYDAY_DIGIT_HINTS) and a bone
    below the hand or foot outside the piece has such a part too. Same as
    secondary_bones.rs digit_line."""
    if any(digit_named(b['name']) for b in chain):
        return True
    line_words = set().union(*(finger_words(b['name']) for b in chain))
    everyday = any(w in EVERYDAY_DIGIT_HINTS for w in line_words)
    zhi = any(zhi_named(b['name']) for b in chain)
    if not everyday and not zhi:
        return False
    line, piece = {b['name'] for b in chain}, set(branch)
    # Every bone below the hand or foot.
    below, seen, following, at = [], {extremity}, list(children.get(extremity, [])), 0
    while at < len(following):
        name = following[at]
        at += 1
        if name in seen:
            continue
        seen.add(name)
        below.append(name)
        following.extend(children.get(name, []))
    off = [n for n in below if n not in line]
    return ((everyday and any(finger_words(n) - line_words for n in off) and not own_piece_name(line, off))
            or (zhi and any(n not in piece and zhi_named(n) for n in below)))


def collarbone_named(name):
    """Named as a collarbone (COLLARBONE_HINTS; ASCII words as whole name parts,
    or anywhere from six letters). Same as secondary_bones.rs collarbone_named."""
    words, n = tokens(name), name.lower()
    return any((h in words or (len(h) >= 6 and h in n)) if h.isascii() else h in n for h in COLLARBONE_HINTS)


def named_breast(name):
    n = name.lower()
    return not named_butt(name) and (any(h in n for h in BREAST_HINTS)
            or ('胸' in n and ('左' in n or '右' in n or any(t in SIDE_WORDS for t in tokens(name))))
            or pinyin_breast(name))


def pinyin_breast(name):
    """PINYIN_BREAST_HINTS anywhere as whole name parts in a row, or
    PINYIN_SIDED_BREAST_HINTS followed directly by a side (or 左/右 in the name
    with the hint at its end), or ending the name directly after a side. Same
    as secondary_bones.rs pinyin_breast."""
    words, sided = tokens(name), '左' in name or '右' in name
    for i in range(len(words)):
        for j in range(i + 1, len(words) + 1):
            run = ''.join(words[i:j])
            if run in PINYIN_BREAST_HINTS:
                return True
            if run in PINYIN_SIDED_BREAST_HINTS and (
                    ((words[j] in SIDE_WORDS or words[j][0] in '左右') if j < len(words) else sided)
                    or (j == len(words) and i > 0 and words[i - 1] in SIDE_WORDS)):
                return True
    return False


def named_butt(name):
    words, n = tokens(name), name.lower()
    return (any(h in words if h.isascii() else h in n for h in BUTT_HINTS)
            or ('尻' in n and '尻尾' not in n)
            or any(''.join(words[i:j]) in PINYIN_BUTT_HINTS
                   for i in range(len(words)) for j in range(i + 1, len(words) + 1)))


def ring_chain(bone, byname, children, source_roles):
    """A closed loop (halo, crown band, hat brim): the single chain that contains
    the bone, from below its body anchor, ends close to where it starts."""
    distance = lambda a, b: math.sqrt(sum((a[k]-b[k])**2 for k in range(3)))
    roles, steps = set(source_roles.values()), 0
    while bone.get('parent') in byname and bone['parent'] not in roles and steps < MAX_BONES:
        bone, steps = byname[bone['parent']], steps + 1
    chain, cursor = [bone], bone['name']
    while children.get(cursor):
        following = children[cursor]
        if len(following) != 1 or len(chain) >= MAX_BONES or following[0] not in byname:
            return False
        cursor = following[0]
        chain.append(byname[cursor])
    path = sum(distance(a['position'], b['position']) for a, b in zip(chain, chain[1:]))
    return len(chain) >= 4 and path > 1e-6 and distance(chain[0]['position'], chain[-1]['position']) < 0.3*path


def facing(byname, children, source_roles):
    """Facing direction in the ground plane, from the feet to the toes (default -Y).
    Only each foot's lowest child counts: the toes are on the ground, while boot
    straps, heels and pendants hanging from the foot can point anywhere."""
    f = [0., 0.]
    for side in ('foot_L', 'foot_R'):
        foot = byname.get(source_roles.get(side))
        if foot is None:
            continue
        toe = None
        for child in children.get(foot['name'], []):
            if child in byname and (toe is None or byname[child]['position'][2] < toe['position'][2]):
                toe = byname[child]
        if toe is not None:
            f[0] += toe['position'][0] - foot['position'][0]
            f[1] += toe['position'][1] - foot['position'][1]
    n = math.sqrt(f[0]**2 + f[1]**2)
    return [0., -1.] if n < 1e-6 else [f[0]/n, f[1]/n]


def torso_chain(byname, source_roles):
    """Torso bones between the pelvis and the neck (or head), where breast bones hang."""
    chain = []
    start = byname.get(source_roles.get('neck') or source_roles.get('head'))
    cursor = byname.get(start.get('parent')) if start else None
    while cursor is not None and len(chain) < 64:
        chain.append(cursor['name'])
        if cursor['name'] == source_roles.get('pelvis'):
            break
        cursor = byname.get(cursor.get('parent'))
    return chain


def body_pair_options(bones, byname, children, weighted, source_roles):
    """Short, weighted, non-role children of torso bones: where breast and butt
    bones hang. Returns (options, torso length, pelvis height, shoulder height)."""
    role_names = set(source_roles.values())
    pelvis, head = byname.get(source_roles.get('pelvis')), byname.get(source_roles.get('head'))
    if pelvis is None or head is None:
        return None
    distance = lambda a, b: math.sqrt(sum((a[k]-b[k])**2 for k in range(3)))
    torso = distance(pelvis['position'], head['position'])
    if torso <= 1e-6:
        return None
    parents = torso_chain(byname, source_roles)
    high = byname.get(source_roles.get('neck'), head)['position'][2]

    def short(bone):
        branch, at = [bone['name']], 0
        while at < len(branch):
            if len(branch) > 3:
                return False
            branch.extend(children.get(branch[at], []))
            at += 1
        return len(branch) <= 3 and all(n not in role_names and n in byname
                                        and distance(byname[n]['position'], bone['position']) <= 0.17*torso
                                        for n in branch)
    options = [b for b in bones if b.get('parent') in parents and b['name'] not in role_names
               and b['name'] in weighted and short(b)]
    return options, torso, pelvis['position'][2], high


def mirrored_pairs(options, byname, children, source_roles, torso, keep):
    """Mirrored pairs among options: same parent, same height and depth, opposite
    sides. keep(forward offset, height) filters by placement."""
    forward = facing(byname, children, source_roles)
    lateral = [-forward[1], forward[0]]

    def place(b):
        p = byname[b['parent']]
        d = [b['position'][0]-p['position'][0], b['position'][1]-p['position'][1]]
        return (d[0]*forward[0] + d[1]*forward[1], d[0]*lateral[0] + d[1]*lateral[1], b['position'][2])
    output = set()
    for i, a in enumerate(options):
        fa, la, za = place(a)
        partners = 0
        for j, b in enumerate(options):
            if j == i or b.get('parent') != a.get('parent'):
                continue
            fb, lb, zb = place(b)
            if (keep(fa, za) and keep(fb, zb) and abs(fa-fb) <= 0.03*torso and abs(za-zb) <= 0.03*torso
                    and la*lb < 0 and abs(la+lb) <= 0.04*torso and 0.06*torso <= abs(la-lb) <= 0.5*torso):
                partners += 1
        if partners == 1 and not rigid_named(a['name']):
            output.add(a['name'])
    return output


def breast_word(name):
    """A breast word anywhere in the name, side or not: BREAST_HINTS, 胸, or a
    pinyin breast word as whole name parts in a row. Same as secondary_bones.rs."""
    n, words = name.lower(), tokens(name)
    return (any(h in n for h in BREAST_HINTS) or '胸' in n
            or any(''.join(words[i:j]) in PINYIN_BREAST_HINTS + PINYIN_SIDED_BREAST_HINTS
                   for i in range(len(words)) for j in range(i + 1, len(words) + 1)))


def branched_breasts(bones, byname, children, weighted, source_roles, torso):
    """Named breast bones that carry a larger branch (a base bone and a ring of
    surface bones): at most NAMED_BREAST_BONES bones, all within
    NAMED_BREAST_REACH torso lengths, none a role, every bone below the root
    named with a breast word and not as another part. A breast bone carrying
    anything else stays as it was. Same as secondary_bones.rs branched_breasts."""
    role_names = set(source_roles.values())
    parents = torso_chain(byname, source_roles)
    distance = lambda a, b: math.sqrt(sum((a[k]-b[k])**2 for k in range(3)))

    def compact(bone):
        branch, at = [bone['name']], 0
        while at < len(branch):
            if len(branch) > NAMED_BREAST_BONES:
                return False
            branch.extend(children.get(branch[at], []))
            at += 1
        return (len(branch) <= NAMED_BREAST_BONES
                and all(n not in role_names and n in byname
                        and distance(byname[n]['position'], bone['position']) <= NAMED_BREAST_REACH*torso for n in branch)
                and all(breast_word(n) and not named_secondary(n) and not rigid_named(n) and not named_butt(n) for n in branch[1:]))
    return {b['name'] for b in bones if b.get('parent') in parents and b['name'] not in role_names
            and b['name'] in weighted and named_breast(b['name']) and compact(b)}


def sided_chest(name):
    """A sided chest name: exactly the word chest and one side word, in either
    order, trailing digits ignored (Chest_L, L_Chest, ChestLeft01; never Chest,
    Chest_Mid or ChestArmor_L). The name alone never makes a breast: only a
    mirrored pair so named on the upper chest counts. Same as secondary_bones.rs."""
    w = tokens(name)
    return len(w) == 2 and ((w[0] == 'chest' and w[1] in SIDE_WORDS) or (w[1] == 'chest' and w[0] in SIDE_WORDS))


def breast_floor(byname, source_roles, pelvis, high):
    """The spine role bone or 35% of the way from the pelvis to the shoulders, whichever is higher."""
    spine = byname.get(source_roles.get('spine'))
    low = spine['position'][2] if spine is not None else pelvis
    return max(low, pelvis + 0.35*(high - pelvis))


def upper_options(options, source_roles):
    """Options that may form an unnamed pair: not on the pelvis, and not named as
    a butt or as another moving part (chest ribbons over the breasts, hair, a cape)."""
    return [b for b in options if b.get('parent') != source_roles.get('pelvis') and not named_butt(b['name']) and not named_secondary(b['name'])]


def sided_chest_pairs(bones, byname, children, weighted, source_roles):
    """Breasts named Chest_L / Chest_R: among the unnamed pair options, a mirrored
    pair so named that is not behind its torso bone, between the breast floor and
    the neck. Same as secondary_bones.rs sided_chest_pairs."""
    found = body_pair_options(bones, byname, children, weighted, source_roles)
    if found is None:
        return set()
    options, torso, pelvis, high = found
    floor = breast_floor(byname, source_roles, pelvis, high)
    chest = [b for b in upper_options(options, source_roles) if sided_chest(b['name'])]
    return mirrored_pairs(chest, byname, children, source_roles, torso, lambda forward, z: forward >= 0. and floor < z < high)


def breast_hubs(bones, byname, children, weighted, source_roles, torso, floor, high):
    """Breasts carried by a joint (wider detection): non-role children of a torso
    bone above the pelvis, weighted or not, with at least two children, whose
    branch has at most NAMED_BREAST_BONES bones, all within NAMED_BREAST_REACH
    torso lengths, at least two of them weighted, none a role or named as another
    part (or a collarbone), and none with rigid bodies; a mirrored pair of them
    whose weighted bones lie, on average, in front of their torso bone by 0.02
    torso lengths, between the breast floor and the neck (placed as in
    mirrored_pairs, by that average). Same as secondary_bones.rs breast_hubs."""
    role_names = set(source_roles.values())
    parents = [n for n in torso_chain(byname, source_roles) if n != source_roles.get('pelvis')]
    distance = lambda a, b: math.sqrt(sum((a[k]-b[k])**2 for k in range(3)))
    bodies = lambda b: any(b.get('physics', {}).get(k) for k in ('dynamic_bodies', 'kinematic_bodies'))

    def branch(name):
        out, at = [name], 0
        while at < len(out) and len(out) <= NAMED_BREAST_BONES:
            out.extend(children.get(out[at], []))
            at += 1
        return out
    centres = {}
    for b in bones:
        if b.get('parent') not in parents or b['name'] in role_names or len(children.get(b['name'], [])) < 2:
            continue
        names = branch(b['name'])
        used = [n for n in names if n in weighted]
        if (len(names) > NAMED_BREAST_BONES or len(used) < 2
                or not all(n in byname and n not in role_names and not named_secondary(n) and not wider_named(n)
                           and not rigid_named(n) and not named_butt(n) and not collarbone_named(n) and not bodies(byname[n])
                           and distance(byname[n]['position'], b['position']) <= NAMED_BREAST_REACH*torso for n in names)):
            continue
        centres[b['name']] = [sum(byname[n]['position'][k] for n in used) / len(used) for k in range(3)]
    forward = facing(byname, children, source_roles)
    lateral = [-forward[1], forward[0]]

    def place(name):
        p, c = byname[byname[name]['parent']]['position'], centres[name]
        d = [c[0]-p[0], c[1]-p[1]]
        return (d[0]*forward[0] + d[1]*forward[1], d[0]*lateral[0] + d[1]*lateral[1], c[2])
    output = set()
    for a in centres:
        fa, la, za = place(a)
        partners = 0
        for b in centres:
            if b == a or byname[b].get('parent') != byname[a].get('parent'):
                continue
            fb, lb, zb = place(b)
            if (min(fa, fb) >= 0.02*torso and floor < za < high and floor < zb < high
                    and abs(fa-fb) <= 0.03*torso and abs(za-zb) <= 0.03*torso
                    and la*lb < 0 and abs(la+lb) <= 0.04*torso and 0.06*torso <= abs(la-lb) <= 0.5*torso):
                partners += 1
        if partners == 1:
            output.add(a)
    return output


def breast_roots(bones, byname, children, weighted, source_roles, wider=False):
    """Breast bones: weighted, short, non-role children of a torso bone that are
    named as breasts, or form a mirrored pair in front of the chest in the upper
    torso, or a mirrored pair named Chest_L / Chest_R on the upper chest (never
    on the pelvis, never a butt). wider: the wider detection's breast rule
    (breast_hubs; collarbones and unnamed pairs above the hubs are not breasts)."""
    found = body_pair_options(bones, byname, children, weighted, source_roles)
    if found is None:
        return set()
    options, torso, pelvis, high = found
    floor = breast_floor(byname, source_roles, pelvis, high)
    output = {b['name'] for b in options if named_breast(b['name'])}
    output |= branched_breasts(bones, byname, children, weighted, source_roles, torso)
    unnamed = [b for b in upper_options(options, source_roles) if not (wider and collarbone_named(b['name']))]
    pairs = mirrored_pairs(unnamed, byname, children, source_roles, torso,
                           lambda forward, z: forward >= 0.02*torso and floor < z < high)
    if wider:
        hubs = breast_hubs(bones, byname, children, weighted, source_roles, torso, floor, high)
        if hubs:
            top = max(byname[n]['position'][2] for n in hubs)
            pairs = {n for n in pairs if byname[n]['position'][2] <= top} | hubs
    output |= pairs
    output |= sided_chest_pairs(bones, byname, children, weighted, source_roles)
    return output


def named_breast_pieces(bones, byname, children, source_roles):
    """Breast pieces by name wherever they hang (also below a joint that is no
    torso bone): a bone named as a breast, no role, whose parent is no bone
    named as a breast (a role may be; a breast's own tip is part of that
    breast), and whose whole branch is as compact as a branched breast's (NAMED_BREAST_BONES, NAMED_BREAST_REACH, no
    role, every bone below it named with a breast word and not as another
    part). A breast bone that carries anything else (a cape, a garment) is no
    breast piece: it moves with that part. Same as secondary_bones.rs
    named_breast_pieces."""
    role_names = set(source_roles.values())
    distance = lambda a, b: math.sqrt(sum((a[k]-b[k])**2 for k in range(3)))
    pelvis, head = byname.get(source_roles.get('pelvis')), byname.get(source_roles.get('head'))
    if pelvis is None or head is None:
        return set()
    torso = distance(pelvis['position'], head['position'])
    if torso <= 1e-6:
        return set()

    def compact(bone):
        branch, at = [bone['name']], 0
        while at < len(branch):
            if len(branch) > NAMED_BREAST_BONES:
                return False
            branch.extend(children.get(branch[at], []))
            at += 1
        return (all(n not in role_names and n in byname
                    and distance(byname[n]['position'], bone['position']) <= NAMED_BREAST_REACH*torso for n in branch)
                and all(breast_word(n) and not named_secondary(n) and not rigid_named(n) and not named_butt(n) for n in branch[1:]))
    return {b['name'] for b in bones if b['name'] not in role_names and named_breast(b['name'])
            and not (b.get('parent') and named_breast(b['parent']) and b['parent'] not in role_names) and compact(b)}


def still_breasts(bones, byname, children, weighted, source_roles):
    """The bones that stay on the chest while breast motion is off or unset:
    every root a breast rule takes (breast_roots with and without the wider
    detection, and named_breast_pieces), every bone below one, and every other
    bone (no role) whose weighted bones below it, itself included, are all such
    bones (a joint the breasts hang from). Same as secondary_bones.rs
    still_breasts and secondary-bones.ts stillBreasts."""
    pending = list(breast_roots(bones, byname, children, weighted, source_roles, False)
                   | breast_roots(bones, byname, children, weighted, source_roles, True)
                   | named_breast_pieces(bones, byname, children, source_roles))
    out = set()
    while pending:
        name = pending.pop()
        if len(out) > 4096 or name in out:
            continue
        out.add(name)
        pending.extend(children.get(name, []))
    out = {n for n in out if n in byname}
    if not out:
        return out
    role_names = set(source_roles.values())
    joints = []
    for bone in bones:
        if bone['name'] in role_names or bone['name'] in out:
            continue
        pending, seen, used, only = [bone['name']], set(), 0, True
        while pending:
            name = pending.pop()
            if len(seen) > 4096 or name in seen:
                continue
            seen.add(name)
            if name in weighted:
                used += 1
                only = only and name in out
            if not only:
                break
            pending.extend(children.get(name, []))
        if only and used:
            joints.append(bone['name'])
    return out | set(joints)


def chest_pair_bones(bones, weighted, source_roles, wider=None):
    """The chest pair the check reports: breast_roots (the wider detection as
    switched) and named_breast_pieces, sorted. Same as secondary_bones.rs
    chest_pair_bones."""
    byname = {b['name']: b for b in bones}
    children = {}
    for bone in bones:
        children.setdefault(bone.get('parent'), []).append(bone['name'])
    found = breast_roots(bones, byname, children, set(weighted), source_roles, WIDER_DETECTION if wider is None else wider)
    return sorted(found | named_breast_pieces(bones, byname, children, source_roles))


def still_breast_bones(bones, weighted, source_roles):
    byname = {b['name']: b for b in bones}
    children = {}
    for bone in bones:
        children.setdefault(bone.get('parent'), []).append(bone['name'])
    return sorted(still_breasts(bones, byname, children, set(weighted), source_roles))


def butt_roots(bones, byname, children, weighted, source_roles, wider=False):
    """Butt bones: short weighted children of a torso bone named as a butt, or a
    mirrored pair low on the hips that is not in front of the body."""
    found = body_pair_options(bones, byname, children, weighted, source_roles)
    if found is None:
        return set()
    options, torso, pelvis, high = found
    breasts = breast_roots(bones, byname, children, weighted, source_roles, wider)
    output = {b['name'] for b in options if named_butt(b['name'])}
    hips = pelvis + 0.25*(high - pelvis)
    output |= mirrored_pairs(options, byname, children, source_roles, torso,
                             lambda forward, z: forward <= 0.02*torso and pelvis - 0.25*torso <= z <= hips)
    return {n for n in output if n not in breasts and not named_breast(n)}


def butt_bones(bones, weighted, source_roles, wider=None):
    byname = {b['name']: b for b in bones}
    children = {}
    for bone in bones:
        children.setdefault(bone.get('parent'), []).append(bone['name'])
    return sorted(butt_roots(bones, byname, children, set(weighted), source_roles, WIDER_DETECTION if wider is None else wider))


def breast_bones(bones, weighted, source_roles, wider=None):
    byname = {b['name']: b for b in bones}
    children = {}
    for bone in bones:
        children.setdefault(bone.get('parent'), []).append(bone['name'])
    return sorted(breast_roots(bones, byname, children, set(weighted), source_roles, WIDER_DETECTION if wider is None else wider))


def side_piece(name, start, byname, children, roles, torso):
    """A short side piece of a hanging piece: the branch at name has at most
    SIDE_PIECE_BONES bones, none a role, all within SIDE_PIECE_REACH torso
    lengths of the bone start it hangs from. Same as secondary_bones.rs side_piece."""
    distance = lambda a, b: math.sqrt(sum((a[k]-b[k])**2 for k in range(3)))
    branch, at = [name], 0
    while at < len(branch) and len(branch) <= SIDE_PIECE_BONES:
        branch.extend(children.get(branch[at], []))
        at += 1
    return (len(branch) <= SIDE_PIECE_BONES
            and all(n in byname and n not in roles and distance(byname[n]['position'], byname[start]['position']) <= SIDE_PIECE_REACH*torso
                    for n in branch))


def hanging_line(name, byname, children, roles, torso, split=True):
    """The main line of a hanging piece at name (wider detection): from each bone
    it goes on to its only child, or to the one child that is not a short side
    piece (side_piece); it ends where every child is one. One joint may carry
    several children that are not short side pieces (chains hanging from one
    shared joint): each must then be such a line without another such joint, and
    the line goes on along the one whose end lies farthest from name (the first
    of equals). None for any other shape. Same as secondary_bones.rs hanging_line."""
    distance = lambda a, b: math.sqrt(sum((a[k]-b[k])**2 for k in range(3)))
    path, cursor = [name], name
    while len(path) < MAX_BONES:
        kids = children.get(cursor, [])
        if any(k not in byname for k in kids):
            return None
        if len(kids) == 1:
            cursor = kids[0]
            path.append(cursor)
            continue
        long = [k for k in kids if not side_piece(k, cursor, byname, children, roles, torso)]
        if not long:
            return path
        if len(long) == 1:
            cursor = long[0]
            path.append(cursor)
            continue
        if not split:
            return None
        lines = [hanging_line(k, byname, children, roles, torso, False) for k in long]
        if any(line is None for line in lines):
            return None
        far = None
        for line in lines:
            if far is None or distance(byname[line[-1]]['position'], byname[name]['position']) > distance(byname[far[-1]]['position'], byname[name]['position']):
                far = line
        return path + far
    return None


def limb_piece(chain, branch, limb, byname, children, source_roles):
    """A piece hanging from the limb role limb (wider detection) hangs and stands
    clear of the limb: the end of its main line (chain) lies below its root by at
    least LIMB_HANG_SHARE of the line's length; every bone of the line after the
    root lies at least LIMB_GAP limb lengths from the limb's line (LIMB_LINES) and
    its end at least LIMB_TIP_GAP, and a root on the limb's line lies within
    LIMB_GAP limb lengths of one of its joints, so twist and helper bones along
    the limb never count (not as the root of a piece either, unless it sits at
    one of the limb's joints); from a hand or foot it leaves the limb's direction by at least
    EXTREMITY_DEGREES and its line is no finger or toe (digit_line: a thumb
    leaves the hand's direction too); and no bone of its branch belongs to a
    gun. Same as secondary_bones.rs limb_piece."""
    first, second = (byname.get(source_roles.get(r)) for r in LIMB_LINES[limb])
    if first is None or second is None:
        return False
    start = first['position']
    axis = [second['position'][k] - start[k] for k in range(3)]
    size = math.sqrt(sum(v*v for v in axis))
    if size <= 1e-6:
        return False
    unit = [v/size for v in axis]

    def off(p):
        d = [p[k] - start[k] for k in range(3)]
        along = sum(d[k]*unit[k] for k in range(3))
        return math.sqrt(sum((d[k] - along*unit[k])**2 for k in range(3))) / size

    def along(p):
        return sum((p[k] - start[k])*unit[k] for k in range(3)) / size
    positions = [b['position'] for b in chain]
    length = sum(math.sqrt(sum((b[k]-a[k])**2 for k in range(3))) for a, b in zip(positions, positions[1:]))
    if length <= 1e-6 or positions[0][2] - positions[-1][2] < LIMB_HANG_SHARE*length:
        return False
    if any(off(p) < LIMB_GAP for p in positions[1:]) or off(positions[-1]) < LIMB_TIP_GAP:
        return False
    # A root on the limb's line away from both of its joints is a twist or helper joint.
    if off(positions[0]) < LIMB_GAP and LIMB_GAP < along(positions[0]) < 1 - LIMB_GAP:
        return False
    if limb.startswith(('hand_', 'foot_')):
        extremity = source_roles.get(limb)
        if extremity is None or digit_line(chain, branch, extremity, children):
            return False
        d = [positions[-1][k] - positions[0][k] for k in range(3)]
        n = math.sqrt(sum(v*v for v in d))
        if n <= 1e-9 or math.degrees(math.acos(max(-1., min(1., sum(d[k]*unit[k] for k in range(3))/n)))) < EXTREMITY_DEGREES:
            return False
    return not any(gun_marks(byname.get(n)) for n in branch)


def hanging_chain(bone, byname, children, weighted, source_roles, wider=False):
    """Unnamed hanging part: a non-role chain of at least three weighted bones on
    the pelvis/spine/chest/neck/head that spans a quarter of the torso. wider: the
    wider detection (hanging_line, limb_piece): also on an arm or leg joint, with
    short side pieces or several chains from one shared joint."""
    roles = set(source_roles.values())
    if bone['name'] in roles:
        return False
    parent = bone.get('parent')
    if not parent:
        return False
    body = any(source_roles.get(r) == parent for r in ('pelvis','spine','chest','neck','head'))
    limb = next((r for r in LIMB_LINES if source_roles.get(r) == parent), None) if wider and not body else None
    if not body and limb is None:
        return False
    pelvis, head = byname.get(source_roles.get('pelvis')), byname.get(source_roles.get('head'))
    if pelvis is None or head is None:
        return False
    distance = lambda a, b: math.sqrt(sum((a[k]-b[k])**2 for k in range(3)))
    torso = distance(pelvis['position'], head['position'])
    if torso <= 1e-6:
        return False
    if wider:
        line = hanging_line(bone['name'], byname, children, roles, torso)
        if line is None:
            return False
        branch, at = [bone['name']], 0
        while at < len(branch) and len(branch) <= MAX_BONES:
            branch.extend(children.get(branch[at], []))
            at += 1
        chain = [byname[n] for n in line]
        if not (len(chain) >= 3 and sum(1 for b in chain if b['name'] in weighted) >= 3
                and not any(n in roles for n in branch)
                and distance(chain[0]['position'], chain[-1]['position']) >= 0.25*torso):
            return False
        return limb is None or limb_piece(chain, branch, limb, byname, children, source_roles)
    chain, cursor = [bone], bone['name']
    while children.get(cursor):
        following = children[cursor]
        if len(following) != 1 or len(chain) >= MAX_BONES or following[0] not in byname:
            return False
        cursor = following[0]
        chain.append(byname[cursor])
    return (len(chain) >= 3 and sum(1 for b in chain if b['name'] in weighted) >= 3
            and not any(b['name'] in roles for b in chain)
            and distance(chain[0]['position'], chain[-1]['position']) >= 0.25*torso)


def drape_fans(bones, weighted, source_roles):
    """Drape fans: {joint: the joint it hangs from as a chain}. A fan is at least
    FAN_JOINTS weighted end joints (no children, no role) side by side under one
    joint that is no role and whose nearest role ancestor is an arm or leg joint
    (LIMB_LINES); taken by distance from that joint, their heads go down, lie on
    one line (each within FAN_LINE of the first-to-last span from it), span at
    least FAN_SPAN torso lengths, and the last one lies at least FAN_OFF_LIMB limb
    lengths from the limb's line (so twist joints along the limb never count).
    The chain hangs under the joint's other weighted child (no role) nearest the
    first head and above it; with none, the fan stays as it is. Same as
    secondary_bones.rs drape_fans."""
    byname = {b['name']: b for b in bones}
    children = {}
    for bone in bones:
        children.setdefault(bone.get('parent'), []).append(bone['name'])
    roles = set(source_roles.values())
    weighted = set(weighted)
    distance = lambda a, b: math.sqrt(sum((a[k]-b[k])**2 for k in range(3)))
    pelvis, head = byname.get(source_roles.get('pelvis')), byname.get(source_roles.get('head'))
    if pelvis is None or head is None:
        return {}
    torso = distance(pelvis['position'], head['position'])
    if torso <= 1e-6:
        return {}
    result = {}
    for parent in sorted(n for n in children if n is not None):
        if parent in roles or parent not in byname:
            continue
        cursor, seen = byname[parent].get('parent'), {parent}
        while cursor is not None and cursor not in roles and cursor in byname and cursor not in seen:
            seen.add(cursor)
            cursor = byname[cursor].get('parent')
        limb = next((r for r in LIMB_LINES if cursor is not None and source_roles.get(r) == cursor), None)
        if limb is None:
            continue
        at = byname[parent]['position']
        leaves = sorted((c for c in children[parent] if c in byname and c in weighted and c not in roles and not children.get(c)),
                        key=lambda c: (distance(byname[c]['position'], at), c))
        if len(leaves) < FAN_JOINTS:
            continue
        points = [byname[c]['position'] for c in leaves]
        if any(b[2] >= a[2] for a, b in zip(points, points[1:])):
            continue
        span = distance(points[0], points[-1])
        if span < FAN_SPAN*torso:
            continue
        unit = [(points[-1][k] - points[0][k])/span for k in range(3)]

        def off_line(p, start, axis):
            d = [p[k] - start[k] for k in range(3)]
            along = sum(d[k]*axis[k] for k in range(3))
            return math.sqrt(max(0., sum(d[k]*d[k] for k in range(3)) - along*along))
        if any(off_line(p, points[0], unit) > FAN_LINE*span for p in points):
            continue
        first, second = (byname.get(source_roles.get(r)) for r in LIMB_LINES[limb])
        if first is None or second is None:
            continue
        size = distance(first['position'], second['position'])
        if size <= 1e-6:
            continue
        axis = [(second['position'][k] - first['position'][k])/size for k in range(3)]
        if off_line(points[-1], first['position'], axis) < FAN_OFF_LIMB*size:
            continue
        above = [c for c in children[parent] if c in byname and c not in leaves and c in weighted and c not in roles
                 and byname[c]['position'][2] > points[0][2]]
        if not above:
            continue
        top = min(above, key=lambda c: (distance(byname[c]['position'], points[0]), c))
        result[leaves[0]] = top
        for upper, lower in zip(leaves, leaves[1:]):
            result[lower] = upper
    return result


def physics_groups(bones, weighted, source_roles, target_roles, breasts=None, butts=None, chest_anchor=CHEST_ANCHOR, wider=None, fans=None):
    """chest_anchor: the chest anchor of cloak_rules.rs (chest_carrier).
    wider: the wider detection (WIDER_DETECTION when None).
    fans: drape fans (DRAPE_FANS when None): each fan's joints are kept as the
    chain drape_fans gives. Whether a joint is a moving part is judged on the
    model's own joints; only the bones a part takes along follow the chain, so
    the joint a fan hangs from never becomes a moving part by it.
    breasts: True adds breast bones as moving parts; False and None leave them
    on the body even when the source gives them physics (still_breasts).
    butts: True adds butt bones as moving parts, False leaves them on the hips
    even when the source gives them physics, None keeps the earlier behavior."""
    byname = {b['name']: b for b in bones}
    if len(byname) != len(bones):
        raise ValueError('Duplicate source bone identities.')
    physical = {b['name'] for b in bones if b.get('physics', {}).get('policy') == BINDING_POLICY
                and isinstance(b['physics'].get('dynamic_bodies'), list)
                and b['physics']['dynamic_bodies']
                and all(isinstance(n, str) and n for n in b['physics']['dynamic_bodies'])}
    children = {}
    for bone in bones:
        children.setdefault(bone.get('parent'), []).append(bone['name'])
    weighted_set = set(weighted)
    wider = WIDER_DETECTION if wider is None else wider
    breast_set = breast_roots(bones, byname, children, weighted_set, source_roles, wider)
    butt_set = butt_roots(bones, byname, children, weighted_set, source_roles, wider)
    # With breast motion off or unset no breast rule's bone moves, also with the rig's own physics.
    still = set() if breasts is True else still_breasts(bones, byname, children, weighted_set, source_roles)
    physical -= still
    if butts is False:
        physical -= butt_set
    verified = set(physical)
    moved = drape_fans(bones, weighted_set, source_roles) if (DRAPE_FANS if fans is None else fans) else {}
    chained = {n: dict(b, parent=moved[n]) if n in moved else b for n, b in byname.items()}
    chained_children = {}
    for bone in bones:
        chained_children.setdefault(chained[bone['name']].get('parent'), []).append(bone['name'])
    for bone in bones:
        if not (named_secondary(bone['name']) or (wider and wider_named(bone['name']))
                or hanging_chain(bone, byname, children, weighted_set, source_roles, wider)
                or gun_charm(bone, byname, children, source_roles)):
            continue
        if (rigid_named(bone['name']) or ring_chain(bone, byname, children, source_roles)
                or bone['name'] in breast_set or bone['name'] in still or (butts is False and bone['name'] in butt_set)):
            continue
        branch, pending = set(), [bone['name']]
        while pending:
            name = pending.pop()
            if name in branch or len(branch) >= MAX_BONES:
                raise ValueError('Secondary chain is cyclic or exceeds 512 bones.')
            branch.add(name)
            pending.extend(chained_children.get(name, []))
        if any(n in verified or n in source_roles.values() or
               any(byname[n].get('physics', {}).get(k) for k in ('dynamic_bodies','kinematic_bodies'))
               for n in branch):
            continue
        used = [byname[n] for n in weighted if n in branch]
        if len(used) >= 2 and any(sum((a-b)**2 for a,b in zip(b['position'],used[0]['position'])) > 1e-10 for b in used[1:]):
            physical.add(bone['name'])
    # A breast (or butt) is usually one weighted bone; it moves as a whole.
    for enabled, found in ((breasts is True, breast_set), (butts is True, butt_set)):
        if not enabled:
            continue
        for root in found:
            if not any(byname[root].get('physics', {}).get(k) for k in ('dynamic_bodies','kinematic_bodies')):
                physical.add(root)
    groups = []
    for root in sorted(physical):
        cursor, seen, has_dynamic_parent = chained[root].get('parent'), {root}, False
        anchor = None
        while cursor is not None:
            if cursor in seen or cursor not in chained:
                raise ValueError('Invalid source physics bone ancestry.')
            seen.add(cursor)
            if cursor in physical:
                has_dynamic_parent = True
            if anchor is None and cursor in source_roles.values():
                anchor = cursor
            cursor = chained[cursor].get('parent')
        if has_dynamic_parent or anchor is None:
            continue
        names, pending = [], [root]
        while pending:
            name = pending.pop(0)
            if name in names or len(names) >= MAX_BONES:
                raise ValueError('Source physics branch is cyclic or exceeds 512 bones.')
            names.append(name)
            pending.extend(sorted(n for n, b in chained.items() if b.get('parent') == name))
        if any(n in source_roles.values() for n in names):
            continue  # Never treat body roles as secondary physics branches.
        used = sorted(set(names) & set(weighted))
        if not used:
            continue
        role = next(r for r, n in sorted(source_roles.items()) if n == anchor)
        destination = target_roles.get(role)
        if not destination:
            continue
        carrier = chest_carrier(role, root, used, byname, source_roles, target_roles) if chest_anchor else None
        if carrier:
            anchor, destination = carrier
        groups.append({'root': root, 'source_anchor': anchor, 'target_anchor': destination,
                       'source_bones': names, 'weighted_bones': used})
    return groups


def chest_carrier(role, root, used, byname, source_roles, target_roles):
    """The chest's source and hero bones when the group rooted at root, found
    under the upper arm of role, is carried by the chest instead (same as
    cloak_rules.rs chest_carrier); None keeps the arm."""
    if not role.startswith('upperarm_'):
        return None
    side = role[len('upperarm_'):]
    p = lambda n: byname[n]['position'] if n in byname else None
    r = p(root)
    shoulder = p(source_roles.get('upperarm_' + side))
    elbow = p(source_roles.get('forearm_' + side))
    hand = p(source_roles.get('hand_' + side))
    if not (r and shoulder and elbow and hand):
        return None
    low = min((p(n) for n in used if p(n)), key=lambda q: q[2], default=r)
    d = [low[k] - r[k] for k in range(3)]
    length = sum(v * v for v in d) ** 0.5
    down = math.degrees(math.acos(max(-1., min(1., -d[2] / length)))) if length > 1e-9 else 180.
    a = [elbow[k] - shoulder[k] for k in range(3)]
    along = sum((r[k] - shoulder[k]) * a[k] for k in range(3)) / max(sum(v * v for v in a), 1e-12)
    if not (down <= CHEST_HANG_DEGREES and low[2] < hand[2] and along < CHEST_SHOULDER_SHARE):
        return None
    chest, target = source_roles.get('chest'), target_roles.get('chest')
    if not chest or not target:
        return None
    return chest, target


def chest_carried_rest(group, transform, maps, source, source_roles, target_roles, kept_scale, parents):
    """The rest map of a kept group the chest carries instead of an arm
    (chest_carrier): the chest's turn, so the group keeps the model's own
    hanging direction when the arms are fitted, with its root where the arm's
    map puts it. Any other group keeps transform."""
    chest = source_roles.get('chest')
    if group['target_anchor'] != target_roles.get('chest') or chest not in maps:
        return transform
    cursor = parents.get(group['root'])
    while cursor is not None and cursor not in source_roles.values():
        cursor = parents.get(cursor)
    arm_role = next((r for r, n in source_roles.items() if n == cursor), None)
    if not (arm_role and arm_role.startswith('upperarm_') and cursor in maps):
        return transform
    root = np.asarray(source[group['root']], dtype=float)[:3, 3]
    u, _, vh = np.linalg.svd(np.asarray(maps[chest], dtype=float)[:3, :3])
    result = np.eye(4)
    result[:3, :3] = (u @ vh) * kept_scale
    result[:3, 3] = (np.asarray(maps[cursor], dtype=float) @ np.r_[root, 1.])[:3] - result[:3, :3] @ root
    return result


def gun_hands(gun):
    """The plan of each hand: the right (or only) gun, then a dual-wield hero's left gun."""
    if not gun:
        return []
    return [gun] + ([gun['left']] if gun.get('left') else [])


def removed_guns(gun):
    """Candidate ids of the guns left out: left-out hands and unused gun-file guns."""
    ids = ['+'.join(hand.get('objects', [])) for hand in gun_hands(gun) if hand.get('action') == 'remove']
    return ids + ['+'.join(objects) for objects in (gun or {}).get('drop', [])]


def kept_bones_problem(groups):
    """The check on the kept groups as a whole: groups that share bones (the first
    pair in the groups' order), then the total against MAX_KEPT_BONES, naming the
    largest groups by bone count and then by root name. Same as secondary_bones.rs
    kept_bones_problem."""
    for at, first in enumerate(groups):
        bones = set(first['source_bones'])
        second = next((g for g in groups[at + 1:] if any(b in bones for b in g['source_bones'])), None)
        if second is not None:
            return SHARED_KEPT_BONES.format(first=first['root'], second=second['root'])
    total = sum(len(g['source_bones']) for g in groups)
    if total <= MAX_KEPT_BONES:
        return None
    largest = sorted(groups, key=lambda g: (-len(g['source_bones']), g['root']))[:LARGEST_NAMED]
    return TOO_MANY_KEPT_BONES.format(total=total, limit=MAX_KEPT_BONES, largest=', '.join(
        KEPT_GROUP_SIZE.format(root=g['root'], count=len(g['source_bones'])) for g in largest))


def selection(options, bones, weighted, source_roles, target_roles, target, gun=None, chest_anchor=None, wider=None, fans=None):
    """gun: the weapon plan of this conversion. Moving parts hanging from a
    replaced gun hang from its main weapon bone (each hand's plan anchor);
    those on a gun that is left out are left out with it. chest_anchor, wider
    and fans: the switches the app sends (the constants here when None). Keep in
    sync with secondary_bones.rs."""
    wider = WIDER_DETECTION if wider is None else wider
    enabled = options.get('preserve_physics_bones', False)
    if not isinstance(enabled, bool):
        raise ValueError('Keep existing physics bones must be on or off.')
    if not enabled:
        return None
    roots = options.get('physics_roots', [])
    if not isinstance(roots, list) or not roots or any(not isinstance(n, str) for n in roots) or len(set(roots)) != len(roots):
        raise ValueError('Choose the detected physics groups to keep.')
    removed = removed_guns(gun)
    if removed:
        roots = [r for r in roots if not any(on_gun(r, bones, source_roles, gun_id) for gun_id in removed)]
        if not roots:
            return None
    breasts = options.get('breast_motion')
    if breasts is not None and not isinstance(breasts, bool):
        raise ValueError('Breast motion must be on or off.')
    butts = options.get('butt_motion')
    if butts is not None and not isinstance(butts, bool):
        raise ValueError('Butt motion must be on or off.')
    if breasts is not True:
        # Breast groups saved with breast motion on (or before it was asked) stay on the chest while it is off or unset.
        chest = set(still_breast_bones(bones, weighted, source_roles))
        roots = [r for r in roots if r not in chest]
        if not roots:
            return None
    if butts is False:
        # Butt groups saved with butt motion on stay on the hips once it is off.
        hips = set(butt_bones(bones, weighted, source_roles, wider))
        roots = [r for r in roots if r not in hips]
        if not roots:
            return None
    choices = {g['root']: g for g in physics_groups(bones, weighted, source_roles, target_roles, breasts, butts,
                                                     CHEST_ANCHOR if chest_anchor is None else chest_anchor, wider, fans)}
    if any(root not in choices for root in roots):
        raise Refused('Some saved moving parts are no longer found in your model. On the Moving parts tab, press Use the detected groups (or Load and check only if you changed the model file).')
    groups = [choices[n] for n in sorted(roots)]
    # Each fitted gun carries its own charms (a copied gun's charms stay on the original gun).
    for hand in gun_hands(gun):
        if hand.get('action') != 'replace' or hand.get('copy'):
            continue
        hand_id = '+'.join(hand.get('objects', []))
        for group in groups:
            if on_gun(group['root'], bones, source_roles, hand_id):
                if not hand.get('anchor'):
                    raise ValueError('The fitted gun has no weapon bone for its charms. Inspect the source again.')
                group['target_anchor'] = hand['anchor']
    problem = kept_bones_problem(groups)
    if problem:
        raise ValueError(problem)
    names = [n for g in groups for n in g['source_bones']]
    target_names = {b['name'] for b in target}
    if any(g['target_anchor'] not in target_names for g in groups):
        raise ValueError('Choose a valid target attachment for source physics bones.')
    exported = exported_names(names)
    for name, output in exported.items():
        if output in target_names or len(output.encode('utf-8')) > 63 or any(ord(c) < 32 or 127 <= ord(c) <= 159 for c in output):
            raise Refused('A preserved physics bone has a conflicting or unsupported name: ' + name)
    seen = {}
    for output in [b['name'] for b in target] + [exported[n] for n in sorted(exported)]:
        first = seen.setdefault(compiler_spelling(output), output)
        if first != output:
            # Named as the model names them: without the prefix of kept bones.
            shown = lambda name: name[len(PREFIX):] if name.startswith(PREFIX) else name
            raise Refused('Bones ' + shown(first) + ' and ' + shown(output) + ' would get the same name in the compiled model: '
                             'the model compiler writes every character other than A–Z, 0–9 and _ as _, so both become '
                             + compiler_spelling(shown(output)) + '. Open Prepare model and click Prepare model again so the '
                             'app gives them distinct names, or rename one of them in Blender.')
    return {'policy': POLICY, 'groups': groups, 'exported_bones': exported,
            'new_physics': False, 'in_game_motion_tested': False}


def extend_target(target, source, parents, plan, anchor_transforms, group_transforms=None, bone_transforms=None):
    """Append exact T*R*S locals; retain original target records unchanged.
    `bone_transforms` gives single bones their own transform (a draped sheet's bones)."""
    result = list(target)
    worlds = {b['name']: np.asarray(b['matrix'], dtype=float) for b in target}
    for group in plan['groups']:
        group_transform = (group_transforms[group['root']] if group_transforms is not None
                           else anchor_transforms[group['source_anchor']])
        for name in group['source_bones']:
            transform = (bone_transforms or {}).get(name, group_transform)
            output = plan['exported_bones'][name]
            parent = group['target_anchor'] if name == group['root'] else plan['exported_bones'][parents[name]]
            mapped = transform @ np.asarray(source[name], dtype=float)
            orientation = mapped[:3, :3]
            size = abs(np.linalg.det(orientation)) ** (1. / 3.)
            if abs(size - 1.) > 1e-6:
                orientation = orientation / size  # a charm on a gun fitted at another scale
            # Reconstruct a proper frame from bpy float32 source orientations.
            world = _local_matrix(mapped[:3, 3], _quaternion(orientation), 1.)
            local = np.linalg.inv(worlds[parent]) @ world
            scale = math.sqrt(float(np.trace(local[:3, :3].T @ local[:3, :3])) / 3.)
            rotation = _quaternion(local[:3, :3] / scale)
            local = _local_matrix(local[:3, 3], rotation, scale)
            world = worlds[parent] @ local
            worlds[output] = world
            result.append({'name': output, 'parent': parent,
                           'local_position': local[:3, 3].tolist(), 'local_rotation': rotation,
                           'local_scale': scale, 'position': world[:3, 3].tolist(),
                           'matrix': world.tolist(), 'inverse_bind_matrix': np.linalg.inv(world).tolist(),
                           'length': 1.})
    return result
