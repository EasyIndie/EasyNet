import json
import unittest
from unittest.mock import Mock
from store_readiness import ROOT, apple, play_files


class Readiness(unittest.TestCase):
    def test_export(self):
        files = play_files(ROOT)
        for lang in ['en-US', 'zh-CN']:
            self.assertEqual(files[lang + '/title.txt'], b'EasyNet Connect')
            self.assertGreaterEqual(sum(k.startswith(lang+'/images/phoneScreenshots/') for k in files), 4)
        self.assertNotIn(b'App access', files['en-US/full_description.txt'])

    def test_read_only_and_redacted(self):
        client = Mock()
        client.get_all.return_value = [dict(id='1', attributes=dict(platform='IOS',
            versionString='1.0', appStoreState='PREPARE_FOR_SUBMISSION'))]
        client.request.return_value = {'included': [
            dict(type='appStoreReviewDetails', attributes=dict(contactEmail='private@example.com')),
            dict(type='appStoreVersionLocalizations', attributes=dict(locale='en-US', description='test'))]}
        rows = apple(client, 'test')
        self.assertEqual(client.request.call_args[0][0], 'GET')
        self.assertNotIn('private@example.com', json.dumps(rows))
        self.assertEqual(rows[0]['missing'], ['contactPhone','contactFirstName','contactLastName',
                                              'build','en-US.supportUrl'])
        client.get_all.return_value = []
        self.assertEqual(apple(client, 'test'), [])


if __name__ == '__main__':
    unittest.main()
