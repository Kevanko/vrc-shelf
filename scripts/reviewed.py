"""Manual catalogue decisions. Keep UI labels independent from disk organization."""
import re
from pathlib import Path
# Filename fragment, display name, author, base, public listing, category override
RULES=[
('awa_release_v','Awa','Mos','Awa','mmmos/Awa',1),
('awa seamless','Awa Seamless','Fara','Awa','',9),
('boybeast sfw - body','Boybeast · Body','','Novabeast','',1),
('nms - boybeast','Boybeast · NMS','DrowsyFirefox','Novabeast','',9),
('novabeast futuristic glasses','Futuristic Glasses','BunnyBVRC','Novabeast','bunnybvrc/jaect',4),
('nardo chain outfit','Gold Chain Set','MainMuse','Nardoragon','mainmuse/GoldChains',4),
('nardochainset','Gold Chain Set','MainMuse','Nardoragon','mainmuse/GoldChains',4),
('novabeastmawdrool','Maw Drool','KuraWulf','Novabeast','kurawulf/uglbq',6),
('rexouiummawdrool','Maw Drool','KuraWulf','Rexouium','kurawulf/uglbq',6),
('chaoscaninemawdrool','Maw Drool','KuraWulf','Chaos Canine','kurawulf/uglbq',6),
('garncard','Cards for VRChat','GarnServo','','garnservo/GarnCard',9),
('nardtailbags','Tail Bags','Polycrow','Nardoragon','polycrow/TailBags',4),
('aidenfur spikypunk','Spiky Punk Hair','Aidenfur','','aidenart/spikypunkbyaidenfur',3),
('aidenfur heaven long','Heaven Long Hair','Aidenfur','','aidenart/Heavenlonghair',3),
('aidenfur coquette','Coquette Hair','Aidenfur','','aidenart/yvgjij',3),
('kurai hairstyle by aidenfur','Kurai Hairstyle','Aidenfur','','aidenart/KuraiHairstyle',3),
('dreamwave hair by aidenfur','DreamWave Hair','Aidenfur','','aidenart/DreamWavebyaidenfur',3),
('dreamwave hair aidenfur','DreamWave Hair','Aidenfur','','aidenart/DreamWavebyaidenfur',3),
('realkisssystem','RealKissSystem','SuperNekoya','','https://booth.pm/ja/items/5354575',9),
('pathfinder tech set - nova','Pathfinder Tech Set','Inked Creations','Novabeast','inkblitz/pathnova',2),
('pathfinder tech set - nardo','Pathfinder Tech Set','Inked Creations','Nardoragon','inkblitz/pathnard',2),
('modularmembers_canine','Modular Members · Canine','Fara','','https://modularmember.wzyss.dev/',9),
('modularmembers_feline','Modular Members · Feline','Fara','','https://modularmember.wzyss.dev/',9),
('vhierarchy 2','vHierarchy 2','kubacho lab','','https://assetstore.unity.com/packages/tools/utilities/vhierarchy-2-253397',8),
('rex_cyberpunk_clothes','Cyberpunk Style Clothes','Lamiho','Rexouium','j/Lamiho/RexiCyberClothes',2),
('muzzle_prefab','Muzzle','Ninja Kvalstern','Canis,Rexouium,Fara','ninjakvalstern/sdbjt',4),
('sandevistan','Sandevistan','CleoZero','Rexouium','cleozero/CleosRexSandevistan',6),
('strappypanties_v1.2_magpie6','Strappy Panties','AcoYeen','Magpie','acoyeen/StrappyPanties',2),
('techfit_capturexlokz','Tech Wear · J01 & P01','CaptureXlokZ','Novabeast','capturexlokz/hidxr',2),
('s01&sk01&p02_capturex','Tech Wear · S01 & SK01 & P02','CaptureXlokZ','Novabeast','capturexlokz/kczlf',2),
("soup's novabeast sps","Soup’s SPS Setup","TimothySoup","Novabeast","timothysoup/Novabeast_SPS",9),
("soup's+nardoragon","Soup’s SPS Setup","TimothySoup","Nardoragon","timothysoup/Nardoragon_SPS",9),
('modularmembers_magpierexouiumsheath','Modular Members · Magpie Rexouium Sheath','Fara','Magpie,Rexouium','https://modularmember.wzyss.dev/',9),
('nardochain3.0','Nardo Chain','','Nardoragon','',4),
('buddyworks expression','BUDDYWORKS Expressions Extension','BUDDYWORKS','','j/BUDDYWORKS/bee',9),
('02_ghostflow_lite','GhostFlow Lite','Sonaveil','','https://booth.pm/en/items/8878395',6),
('r.e.p.o. follower','R.E.P.O. Robot Follower','POINTLESS','','pointlesscreations/REPORobot',4),
('oversizedtshirt','Oversized T-Shirt','Polycrow','Nardoragon','polycrow/NardTshirt',2),
('rexdronevisor','Rexouium Drone Visor','Niko Dev','Rexouium','nikodevr/RexouiumDroneVisor',4),
('novabeast fishnet','Novabeast Fishnet and Latex Socks','Adamant Unicorn','Novabeast','adamantunicorn/Nfishnet',2),
('feather+earring+novabeast','Feather Earring','Yoffris','Novabeast','yoffris/osqumw',4),
('night+tech','Night Tech','Coofie','Novabeast','j/Coofie_/aCQLN',2),
('swimwear_v1.4','Swimwear','SturmWolf','Lunabeast,Novabeast,Ziva','j/SturmWolf/Swimwear',2),
('fluffy+tail+v2+by+novaicnight','Fluffy Tail','NovaicNight','','j/NovaicNight/FluffyTail',4),
('r.e.p.o follower','R.E.P.O. Robot Follower','POINTLESS','','pointlesscreations/REPORobot',4),
('voice-reactive-halo','Voice Reactive Halo','POINTLESS','','j/POINTLESS/VoiceReactiveHalo',4),
('fake portals','Fake Portals','Tonicc','','tonicc/fakeportals',6),
('rose','Rose','Tonicc','','tonicc/rose',4),
('techcollar.v2','TechCollar V2','OFFBITE','Rexouium,Canis,Fara,RevampCanisWoof','ninjakvalstern/ntkva',4),
('novatechpants','Novabeast Tech Pants','Sesilaso','Novabeast','sesilaso/NovaTechPants',2),
('novatechware_v1','Nova Tech Wear','DaSteel','Novabeast','dasteel/NovaTechwear',2),
('nb_partypunk','Partypunk Set','Polycrow','Novabeast','polycrow/Partypunk',2),
('techravenova','Tech-Rave Fit','RancherG','Novabeast','j/RancherG/oQqY0',2),
('polytool','Polytool','MarkCreator','','markcreator/Polytool',8),
('demiheart techwear','TechWear Pants','DemiHeart','Novabeast','demiheart/dyrcn',2),
('ikehud_','IkeHUD','Ikeiwa','','ikeiwa/ikehud',9),
('blackholeeyes_satur','Blackhole Eye Shader','Zekk','','zekk/BlackholeEyeShader',5),
('zekks_blackhole_eye','Blackhole Eye Shader','Zekk','','zekk/BlackholeEyeShader',5),
('thiccwater','Thicc Water','Pleasure Arcade','','pleasurearcade/thiccwater',6),
('goloco.v','GoGo Loco','Franada','','franadavrc/gogoloco',9),
('ragdollsystem-','Ragdoll System','VRLabs','','https://github.com/VRLabs/Ragdoll-System',9),
('vrcquesttools-v','VRCQuestTools','kurotu','','https://github.com/kurotu/VRCQuestTools',8),
('vrcfury-installer','VRCFury Installer','VRCFury','','https://github.com/VRCFury/VRCFury',8),
('pumkinsavatartools','Pumkin’s Avatar Tools','rurre','','https://github.com/rurre/PumkinsAvatarTools',8),
('rurre.pumki','Pumkin’s Avatar Tools','rurre','','https://github.com/rurre/PumkinsAvatarTools',8),
('lyuma.av3emulator','Avatars 3.0 Emulator','Lyuma','','https://github.com/lyuma/Av3Emulator',8),
('gesturesmanager','Gesture Manager','BlackStartx','','https://github.com/BlackStartx/VRC-Gesture-Manager',8),
('gesturemanager3','Gesture Manager','BlackStartx','','https://github.com/BlackStartx/VRC-Gesture-Manager',8),
('vrlabs.av3manager','Avatars 3.0 Manager','VRLabs','','https://github.com/VRLabs/Avatars-3.0-Manager',8),
('avatars_3.0_manag','Avatars 3.0 Manager','VRLabs','','https://github.com/VRLabs/Avatars-3.0-Manager',8),
('rinneganeyeshader','Rinnegan Eye Shader','NeonGamer','','',5),
('vrmodels_store_diamon','Diamond Eye Shader','NeonGamer','','',5),
('aitoskr','Nardoragon Piercing & Ring Pack','Aitoskr','Nardoragon','j/Aitoskr/NardoragonAccessoriesPack',4),
('valuefactory_nardoragon_canine','Nardoragon Canine Teeth','ValueFactory','Nardoragon','valuef/nardo-teeth',4),
('hynoeyes','Hypno Eyes','ValueFactory','','valuef/hypno-eyes',5),
('zekkssoftoutlineshader','Soft Outline Shader','Zekk','','zekk/SoftOutlineShader',5),
('zekkswirelightshader','Wirelight Plexus','Zekk','','zekk/WirelightPlexus',5),
('nardoshading','Nardo Shading','Pawlygon','Nardoragon','',10),
('rex_v005_vrcft_addon','Rexouium VRCFT Addon','AdJerry91','Rexouium','',9),
('novabeast_ft_patcher','Novabeast FT Patcher','Pawlygon','Novabeast','',9),
('jas for nova','Just a Slit','DrowsyFirefox','Novabeast','j/DrowsyFirefox/JaSNova',9),
('jas','Just a Slit','DrowsyFirefox','Nardoragon','j/DrowsyFirefox/JaS',9),
('nms_nardo','Nardo Modular Sheath','DrowsyFirefox','Nardoragon','j/DrowsyFirefox/NardoModularSheath',9),
('vrchairunity','VRChair','Wuffwick','','wuffwick/VRChair',9),
('domain-expansion-infinite','Domain Expansion · Infinite 67','Floppiii','','floppiiivr/67',6),
('vio_67','67 for VRChat','Violentpainter','','violentpainter/67-for-vrc',6),
('networkpinger','Network Pinger','wetty_serial','','https://booth.pm/ja/items/6743553',8),
('strongest sorcerer','The Strongest Sorcerer','Zepwlert','','j/Zepwlert/TheStrongest',6),
('spirals+by','Spirals & Ribbons','GEEKILL',None,'geekill/spirals',4),
('nardomawdrool','Maw Drool','KuraWulf','Nardoragon','kurawulf/uglbq',6),
('lunavrc nova punk','Nova Punk','LunaVRC','Novabeast','',2),
('nova party outfit','Nova Party Outfit','','Novabeast','',2),
('novabeast+warmers','Novabeast Warmers','','Novabeast','',2),
('novabeastfemboyoutfit','Novabeast Femboy Outfit','','Novabeast','',2),
('novapunkv2','Nova Punk V2','','Novabeast','',2),
('skirt_and_shirt','Skirt & Shirt Uniform Set','BurnsyShine',None,'burnstoshine/uniform',2),
('novabeast-punk-vest','Novabeast Punk Vest','UniversalAngel','Novabeast','j/UniversalAngel/NovaPunkVest',2),
('wrestler_outfit','Wrestler Outfit','Perfecto','Novabeast,KFN','j/perfecto/WrestlerNovaKFN',2),
('novabeast_bangs','Novabeast Bangs Hair','Ivri','Novabeast','ivri/NovaBeastBangsHair',3),
('novabeast piercing','Novabeast Piercing Pack','','Novabeast','',4),
('novabeast_shading','Novabeast Shading','Pawlygon','Novabeast','pawlygon/novabeast-shading-pack',10),
('boopfx_k9','K9 & Feline Nose · Boop FX','Violentpainter','Novabeast','j/violentpainter/novanose-boop-fx',6),
('novabeastpatandboop','Head Pat and Nose Boop','WereWoofPaws','Novabeast','werewoofpaws/NovabeastHeadPatNoseBoop',6),
('disko v','Disko Rex','','Rexouium','',1),
('rexouium ear fluff','Rexouium Ear Fluff','NeomiFloof','Rexouium','neomifloof/tccuk',3),
('mantis_blade','Mantis Blades','Angelestro','Rexouium','angelestro/vvqsd',4),
('cheerleader_fukaoni','Cheerleader','FukaOni','Novabeast','fukaoni/novacheerleader',2),
('femboyoutfit_for3','Femboy Outfit','Alfy','Nardoragon','alfyb/femboy',2),
('s01&sk01','Tech Wear · S01 / SK01 / P02','CaptureXlokZ','Novabeast','j/CaptureXlokZ/C6u2T',2),
('angel+halo','Angel Halo','','','',4),
('bad_dragon_accessories','Bad Dragon Accessories','','','',4),
('headstrap -','Head Strap','DaSteel','Novabeast','dasteel/HeadStrap',4),
('holographic ankle','Holographic Ankle Band','POINTLESS','','j/POINTLESS/HolographicAnkleBand',4),
('shareablehalosys','Shareable Halo System','ThatFatKidsMom','','j/ThatFatKidsMom/Halos',4),
('zeewix follower','Zeewix Follower','Natch_Deux','','j/Natch_Deux/Zeewix',4),
('2.2 liltoon','lilToon','lilxyzw','','https://github.com/lilxyzw/lilToon',5),
('astraleye','Astral Eye Shader','NeonGamer','','n02/AstralEyeShader',5),
('banana lensshader','Banana Lens Shader','BananaBread','','j/BananaBread/vPYIA',5),
('banana_lensshader','Banana Lens Shader','BananaBread','','j/BananaBread/vPYIA',5),
('clockeyeshader','Clock Eye Shader','NeonGamer','','n02/ClockEyeShader',5),
('orbits shader','Orbits Shader · Somna','ValueFactory','','valuef/orbits-stars-planets-shader-somna',5),
('starlighteye','Starlight Eye Shader','NeonGamer','','n02/StarlightEyeShader',5),
('poi_toon','Poiyomi Toon','Poiyomi','','https://github.com/poiyomi/PoiyomiToonShader',5),
('domain-expansion','Domain Expansion · Infinite 67','Floppiii','','floppiiivr/67',6),
('step particles','Avatar Step Particles','POINTLESS','','pointlesscreations/StepParticles',6),
('vio_frostbreathing','Frost Breathing & Ice Sneeze','Violentpainter','','violentpainter/vfx-frost-breathing',6),
('global purr','Global Purr','Amanska','','j/Amanska/globalpurrheadpat',9),
('aether wings','Aether Wings','',None,'',4),
('smartgunv','SmartGun','',None,'',4)]
def url(s):
    if not s or s.startswith('https:'):return s
    if s.startswith('j/'):return 'https://jinxxy.com/'+s[2:]
    a,b=s.split('/');return f'https://{a}.gumroad.com/l/{b}'
STORES={'verified-'+s:url(s) for *_,s,c in RULES if s}
STORES['poipro']='https://www.poiyomi.com/download'
STORES['bonk']='https://zepwlert.gumroad.com/l/Bonk'
STORES['twistpaws']='https://jinxxy.com/TwistDGN/ciYIb'
STORES['foxipaws-nebula']='https://foxipaws.gumroad.com/l/Nebula2'
STORES['azuki-mayu']='https://azukitiger.gumroad.com/l/mayu'
def update(p,r):
    s=p.stem.lower()
    if s in ('bonk supreme','bonk greatness','bonk basics') or (s=='bonk' and any('ZepAssets/Bonk/' in name for name in r.get('evidence',[]))):
        r.update(author='Zepwlert',title='Bonk!',bases=[],store='bonk',category='06 - Effects',reviewed=True,fit=s[5:].title())
        return r
    if 'poi' in s and r.get('title')=='Poiyomi Pro':r.update(author='Poiyomi',store='poipro',reviewed=True,category='05 - Shaders')
    if s.startswith(('felky_','scally_','dracky ','tappy ')):
        r.update(author='DrowsyFirefox',bases=['Novabeast' if 'nova' in s else 'Nardoragon'],category='09 - Systems')
    for needle,name,author,base,link,c in RULES:
        if (s==needle if needle in ('jas','rose') else needle in s):
            r.update(title=name,author=author,reviewed=True,store='verified-'+link if link else '',category={1:'01 - Avatars',2:'02 - Clothing',3:'03 - Hair',4:'04 - Accessories',5:'05 - Shaders',6:'06 - Effects',8:'08 - Tools',9:'09 - Systems',10:'10 - Textures'}[c])
            if base is not None:r['bases']=base.split(',') if base else []
            if needle=='skirt_and_shirt':
                edition=next((x for x in ('Novabeast','Nardoragon','Stellaura') if x.lower() in s),None)
                if edition:r['bases']=[edition]
            break
    return r
