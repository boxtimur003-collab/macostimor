"""Exercise the build checker offline, without publishing or fetching artifacts."""
import json
import unittest
from live_version import latest


class Checker(unittest.TestCase):
    def setUp(self):
        self.run = dict(id=45, head_branch="main", event="push", conclusion="success", head_sha="a"*40)
        self.iso = dict(id=18, name="Timor-OS-Live-amd64", size_in_bytes=345, expired=False)

    def fetch(self, url):
        if "/workflows/" in url:
            self.assertIn("status=success", url)
            return json.dumps({"workflow_runs": [self.run]})
        if url.endswith("/Cargo.toml"):
            self.assertIn(self.run["head_sha"], url)
            return '[package]\nversion="0.10.0"'
        self.assertTrue(url.endswith("/runs/45/artifacts"))
        return json.dumps({"artifacts": [self.iso]})

    def test_available(self):
        self.assertEqual(latest(self.fetch), ("0.10.0",45,18))

    def test_expired_or_wrong(self):
        for key,value in [("expired",True),("name","screenshots"),("size_in_bytes",0)]:
            with self.subTest(key=key):
                original=self.iso[key]
                self.iso[key]=value
                self.assertEqual(latest(self.fetch)[2],0)
                self.iso[key]=original

    def test_failed_or_wrong_branch(self):
        for key,value in [("head_branch","dev"),("conclusion","failure"),("head_sha","bad"),("event","pull_request")]:
            original=self.run[key]
            self.run[key]=value
            with self.assertRaises(ValueError):
                latest(self.fetch)
            self.run[key]=original


if __name__ == "__main__":
    unittest.main()
