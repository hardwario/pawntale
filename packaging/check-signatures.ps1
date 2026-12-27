# Copyright (C) 2026 HARDWARIO a.s.
# SPDX-License-Identifier: GPL-3.0-or-later
# Stops if one of the files has no valid signature of HARDWARIO with a timestamp. The certificates are valid for a few days
# only. The timestamp is what keeps a signature good after that.
# Usage: packaging\check-signatures.ps1 <file>...
$ErrorActionPreference = "Stop"
if ($args.Count -eq 0) { throw "no files to check" }
foreach ($file in $args) {
    $signature = Get-AuthenticodeSignature $file
    $name = Split-Path $file -Leaf
    if ($signature.Status -ne "Valid") { throw "${name}: $($signature.Status) $($signature.StatusMessage)" }
    if ($signature.SignerCertificate.Subject -notlike "*HARDWARIO a.s.*") { throw "${name}: signed by $($signature.SignerCertificate.Subject)" }
    if (-not $signature.TimeStamperCertificate) { throw "${name}: no timestamp" }
    "${name}: signed by $($signature.SignerCertificate.Subject), timestamp by $($signature.TimeStamperCertificate.Subject)"
}
