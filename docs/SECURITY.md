# Security and Permissions

## Execution boundary

Actions run locally after an explicit user trigger. Imported content is data, not a script. Do not add arbitrary shell execution as an enabled-by-default action. Validate action names, lengths, delay bounds, and total execution duration before dispatch.

## Permissions

Global shortcut registration and simulated input may require OS permissions. Explain each permission at the point of use, report current status from the platform adapter, and offer a recoverable path after denial. The current UI does not yet show live permission status. Window management may require separate native APIs and must fail visibly when unavailable.

## Library files and community

Parse JSON with limits, preserve the source file on errors, and write atomically. Do not log typed text or private macro content unnecessarily. A future catalog must authenticate publishing, scan/validate uploads, support takedowns and reports, and avoid presenting unverified uploads as trusted.
