"""Offline checks for ambiguous shop names and model editions."""
import sys
import unittest
from pathlib import Path
from unittest.mock import patch
sys.path.insert(0,str(Path(__file__).resolve().parent))
import discover

class StoreTests(unittest.TestCase):
    def test_prefab_identity_needs_complete_set(self):
        import products
        sample=dict(category='02 - Clothing',bases=['Nardoragon'],entries=25,prefabs=1,store='')
        records={s:dict(sample,sha=s) for s in 'abcd'}
        records['a']['store']='nardoragon'
        records['d']['prefabs']=2
        members={s:{'guid':dict(sha='same')} for s in records}
        members['c']['guid']['sha']='different'
        products.match_prefab_sets(records,members)
        self.assertEqual(records['b']['store'],'nardoragon')
        self.assertFalse(records['c']['store'] or records['d']['store'])
        records['d'].update(store='novabeast',prefabs=1)
        products.match_prefab_sets(records,members)
        self.assertFalse(records['b']['store'])
    def test_retexture_is_not_the_model(self):
        result=dict(score=100,name='Jex Texture for Aether Wings',url='https://tester.gumroad.com/l/model')
        self.assertFalse(discover.confident([result],'aether wings',dict(objects=['Tester Aether Wings'],bases=[])))
    def test_distribution_identity(self):
        import products,library
        def description(filename,examples):
            p=Path(filename+'.unitypackage')
            return products.describe(p,library.refine(p,library.classify(p,examples)),{'examples':examples})
        jacket=description('Nardoragon Jacket',['Assets/Poiyomi/Shader.shader'])
        self.assertEqual(jacket['category'],'02 - Clothing')
        self.assertFalse(jacket.get('store'))
        self.assertEqual(description('Hypno Eyes Full 3.0',['ValueFactory/Prefab'])['store'],'verified-valuef/hypno-eyes')
        self.assertEqual(description('DreamWave Hair by Aidenfur',[])['store'],'verified-aidenart/DreamWavebyaidenfur')
        self.assertFalse(description('DreamWave Hair by Someone Else',[]).get('store'))
        self.assertEqual(description('Pathfinder Tech Set - Nova - 1.01',[])['store'],'verified-inkblitz/pathnova')
        self.assertEqual(description('Pathfinder Tech Set - Nardoragon - 1.02',[])['store'],'verified-inkblitz/pathnard')
        self.assertEqual(description('skirt_and_shirt_uniform_for_nardoragon',[])['bases'],['Nardoragon'])
    def test_avatar_variants_need_internal_evidence(self):
        import products,library
        for name,fit in [('Nebula Quest FT V2','Quest · FT'),('NEBULA+PC+V1.07','PC')]:
            p=Path(name+'.unitypackage')
            def identify(roots):
                return products.describe(p,library.refine(p,library.classify(p,[])),{'roots':roots})
            self.assertNotEqual(identify([])['store'],'foxipaws-nebula')
            match=identify([['!PROTO',120]])
            self.assertEqual((match['store'],match['fit'],match['category']),('foxipaws-nebula',fit,'01 - Avatars'))
    def test_gallery_sources(self):
        from media import gallery_urls
        cdn='https://public-files.gumroad.com/'
        page='{"covers":[{"type":"image","url":"'+cdn+'main"},{"type":"image","url":"'+cdn+'second"},{"type":"video","url":"'+cdn+'video"}]}'
        page+=r'\u003cimg src=\"https://public-files.gumroad.com/detail\"\u003e'
        self.assertEqual(gallery_urls(page,cdn+'main'),[cdn+'second',cdn+'detail'])
        folder='https://jinxxy-c.jinxxy-cdn.com/cdn-cgi/image/format=auto/owner/product/'
        self.assertEqual(gallery_urls(folder+'a.png '+folder+'b.png '+folder+'b.png '+folder.replace('product','other')+'c.png',folder+'a.png'),[folder+'b.png'])

    def test_public_parsers(self):
        def page(url):
            if 'jinxxy' in url:
                return b'<a href="/Tailor/a"><div class="hover"></div><div><img src="pic" alt="Nova &amp; Nardo"></div></a>'
            return b'<li><a href="https://tailor.gumroad.com/l/a">Nova &amp; Nardo</a></li>'
        with patch.object(discover,'get',page):
            self.assertEqual(list(discover.results('nova')),[
                ('https://tailor.gumroad.com/l/a','Nova & Nardo'),
                ('https://jinxxy.com/Tailor/a','Nova & Nardo')])

    def test_conflicting_model(self):
        self.assertEqual(discover.score('street hoodie','Street Hoodie for Mayu',
            'https://jinxxy.com/Tailor/x',['Novabeast']),0)

    def test_seller_conflict(self):
        first=dict(score=99,name='Novabeast Coat',url='https://tailor.gumroad.com/l/coat')
        second=dict(score=98,name='Novabeast Coat',url='https://jinxxy.com/Other/x')
        row=dict(bases=['Novabeast'])
        self.assertFalse(discover.confident([first,second],'novabeast coat',row))
        second['url']='https://jinxxy.com/Tailor/x'
        self.assertTrue(discover.confident([first,second],'novabeast coat',row))
        self.assertFalse(discover.confident([first],'novabeast coat',dict(bases=[])))

    def test_base_only_excludes_outfits(self):
        url='https://jinxxy.com/Marakusa/naali'
        self.assertEqual(discover.score('Naali','Naali - VRChat (PC + Quest)',url,[]),100)
        self.assertEqual(discover.score('Naali','Naali Summerwear Pack',url,[]),0)

if __name__=='__main__':unittest.main()
