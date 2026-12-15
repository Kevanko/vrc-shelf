import sys
import unittest
from pathlib import Path
sys.path.insert(0,str(Path(__file__).resolve().parent))
from vpm_plan import allows, conflicts, parse


class ResolutionTests(unittest.TestCase):
    def test_local_consumer(self):
        tree={'shader':{'audio':'2.x.x'}}
        old={'shader':'1.0.0','audio':'2.1.0'}
        self.assertTrue(list(conflicts(tree,old,dict(old,audio='3.1.2'))))
        self.assertFalse(list(conflicts(tree,old,dict(old,audio='2.2.0'))))
        self.assertFalse(list(conflicts(tree,old,{'audio':'3.1.2'})))

    def test_ranges(self):
        for spec in ['3.2 - 3.10','>=3.5.2 < 3.11.X','~3.10.1','^3.9.9','2.* || 3.10.x']:
            self.assertTrue(allows(spec,'3.10.7'),spec)
            self.assertFalse(allows(spec,'4.0.0'),spec)
        self.assertFalse(allows('^0.2.0','0.3.0'))
        self.assertFalse(allows('3.2 - 3.10','3.11.0'))
        self.assertIsNone(allows('>=3.2.0-beta.2','3.2.0'))

    def test_guard(self):
        for plan in ['remove~com.vrchat.core.vpm-resolver~','remove~com.unity.modules.audio~','remove~a~,remove~a~']:
            with self.assertRaises(ValueError):
                parse(plan)


if __name__=='__main__':
    unittest.main()
