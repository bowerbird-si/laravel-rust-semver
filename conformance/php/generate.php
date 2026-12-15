<?php

// Runs every case in ../cases through composer/semver and writes ../fixtures/<group>.json with a
// provenance header.

declare(strict_types=1);

require __DIR__ . '/vendor/autoload.php';

use Composer\Semver\Comparator;
use Composer\Semver\CompilingMatcher;
use Composer\Semver\Constraint\Bound;
use Composer\Semver\Constraint\Constraint;
use Composer\Semver\Constraint\ConstraintInterface;
use Composer\Semver\Constraint\MatchAllConstraint;
use Composer\Semver\Constraint\MatchNoneConstraint;
use Composer\Semver\Constraint\MultiConstraint;
use Composer\Semver\Interval;
use Composer\Semver\Intervals;
use Composer\Semver\Semver;
use Composer\Semver\VersionParser;

$casesDir = dirname(__DIR__) . '/cases';
$outDir = dirname(__DIR__) . '/fixtures';
@mkdir($outDir, 0o755, true);

$installed = json_decode((string) file_get_contents(__DIR__ . '/vendor/composer/installed.json'), true, flags: JSON_THROW_ON_ERROR);
$versions = [];
foreach ($installed['packages'] ?? $installed as $package) {
    $versions[$package['name']] = $package['version'];
}
ksort($versions);

$files = glob($casesDir . '/*.json') ?: [];
sort($files);

foreach ($files as $file) {
    $group = basename($file, '.json');
    $cases = json_decode((string) file_get_contents($file), true, flags: JSON_THROW_ON_ERROR);
    $out = [];
    foreach ($cases['cases'] as $case) {
        $out[] = [
            'id' => $case['id'],
            'fn' => $case['fn'],
            'args' => $case['args'],
            'out' => dispatch($case),
        ];
    }
    $fixture = [
        'generated_by' => [
            'format_version' => 1,
            'generator' => 'conformance/php/generate.php',
            'php' => PHP_VERSION,
            'packages' => $versions,
        ],
        'group' => $group,
        'cases' => $out,
    ];
    file_put_contents(
        "$outDir/$group.json",
        json_encode($fixture, JSON_PRETTY_PRINT | JSON_UNESCAPED_SLASHES | JSON_UNESCAPED_UNICODE) . "\n"
    );
}

/** @param array<string, mixed> $spec */
function buildConstraint(array $spec): ConstraintInterface
{
    $kind = $spec['kind'];
    if ($kind === 'parsed') {
        $parser = new VersionParser();
        return $parser->parseConstraints((string) $spec['expr']);
    }
    if ($kind === 'single') {
        $c = new Constraint((string) $spec['op'], (string) $spec['version']);
        if (array_key_exists('pretty', $spec)) {
            $c->setPrettyString($spec['pretty'] === null ? null : (string) $spec['pretty']);
        }
        return $c;
    }
    if ($kind === 'multi') {
        $items = array_map(static fn (array $item): ConstraintInterface => buildConstraint($item), $spec['constraints']);
        $conjunctive = (bool) ($spec['conjunctive'] ?? true);
        $c = new MultiConstraint($items, $conjunctive);
        if (array_key_exists('pretty', $spec)) {
            $c->setPrettyString($spec['pretty'] === null ? null : (string) $spec['pretty']);
        }
        return $c;
    }
    if ($kind === 'match_all') {
        $c = new MatchAllConstraint();
        if (array_key_exists('pretty', $spec)) {
            $c->setPrettyString($spec['pretty'] === null ? null : (string) $spec['pretty']);
        }
        return $c;
    }
    if ($kind === 'match_none') {
        $c = new MatchNoneConstraint();
        if (array_key_exists('pretty', $spec)) {
            $c->setPrettyString($spec['pretty'] === null ? null : (string) $spec['pretty']);
        }
        return $c;
    }
    throw new InvalidArgumentException("unknown constraint spec kind: $kind");
}

function constraintKind(ConstraintInterface $c): string
{
    if ($c instanceof MatchAllConstraint) {
        return 'match_all';
    }
    if ($c instanceof MatchNoneConstraint) {
        return 'match_none';
    }
    if ($c instanceof MultiConstraint) {
        return 'multi';
    }
    if ($c instanceof Constraint) {
        return 'constraint';
    }
    return get_class($c);
}

/** @return array{version: string, inclusive: bool} */
function boundToArray(Bound $b): array
{
    return [
        'version' => $b->getVersion(),
        'inclusive' => $b->isInclusive(),
    ];
}

/** @param array<string, mixed> $case */
function dispatch(array $case): array
{
    $args = $case['args'];
    $parser = new VersionParser();

    try {
        $value = match ($case['fn']) {
            'version_parser.parse_stability' => VersionParser::parseStability((string) $args['version']),
            'version_parser.normalize_stability' => VersionParser::normalizeStability((string) $args['stability']),
            'version_parser.is_valid' => $parser->isValid((string) $args['version']),
            'version_parser.normalize' => array_key_exists('full_version', $args)
                ? $parser->normalize((string) $args['version'], $args['full_version'] === null ? null : (string) $args['full_version'])
                : $parser->normalize((string) $args['version']),
            'version_parser.normalize_branch' => $parser->normalizeBranch((string) $args['name']),
            'version_parser.normalize_default_branch' => $parser->normalizeDefaultBranch((string) $args['name']),
            'version_parser.parse_numeric_alias_prefix' => (static function () use ($parser, $args): ?string {
                $res = $parser->parseNumericAliasPrefix((string) $args['branch']);
                return $res === false ? null : $res;
            })(),
            'version_parser.parse_constraints' => (static function () use ($parser, $args): array {
                $c = $parser->parseConstraints((string) $args['constraints']);
                return [
                    'kind' => constraintKind($c),
                    'string' => (string) $c,
                    'pretty' => $c->getPrettyString(),
                    'lower_bound' => boundToArray($c->getLowerBound()),
                    'upper_bound' => boundToArray($c->getUpperBound()),
                ];
            })(),
            'semver.satisfies' => Semver::satisfies((string) $args['version'], (string) $args['constraints']),
            'semver.satisfied_by' => Semver::satisfiedBy($args['versions'], (string) $args['constraints']),
            'semver.sort' => Semver::sort($args['versions']),
            'semver.rsort' => Semver::rsort($args['versions']),
            'comparator.greater_than' => Comparator::greaterThan((string) $args['version1'], (string) $args['version2']),
            'comparator.greater_than_or_equal_to' => Comparator::greaterThanOrEqualTo((string) $args['version1'], (string) $args['version2']),
            'comparator.less_than' => Comparator::lessThan((string) $args['version1'], (string) $args['version2']),
            'comparator.less_than_or_equal_to' => Comparator::lessThanOrEqualTo((string) $args['version1'], (string) $args['version2']),
            'comparator.equal_to' => Comparator::equalTo((string) $args['version1'], (string) $args['version2']),
            'comparator.not_equal_to' => Comparator::notEqualTo((string) $args['version1'], (string) $args['version2']),
            'comparator.compare' => Comparator::compare((string) $args['version1'], (string) $args['operator'], (string) $args['version2']),
            'constraint.new' => (static function () use ($args): array {
                $c = new Constraint((string) $args['operator'], (string) $args['version']);
                if (array_key_exists('pretty', $args)) {
                    $c->setPrettyString($args['pretty'] === null ? null : (string) $args['pretty']);
                }
                return [
                    'operator' => $c->getOperator(),
                    'version' => $c->getVersion(),
                    'string' => (string) $c,
                    'pretty' => $c->getPrettyString(),
                    'lower_bound' => boundToArray($c->getLowerBound()),
                    'upper_bound' => boundToArray($c->getUpperBound()),
                ];
            })(),
            'constraint.matches' => buildConstraint($args['a'])->matches(buildConstraint($args['b'])),
            'constraint.match_specific' => (new Constraint((string) $args['a_op'], (string) $args['a_ver']))
                ->matchSpecific(
                    new Constraint((string) $args['b_op'], (string) $args['b_ver']),
                    (bool) ($args['compare_branches'] ?? false)
                ),
            'constraint.version_compare' => (new Constraint('==', '1.0.0.0'))
                ->versionCompare(
                    (string) $args['a'],
                    (string) $args['b'],
                    (string) $args['operator'],
                    (bool) ($args['compare_branches'] ?? false)
                ),
            'multi_constraint.new' => (static function () use ($args): array {
                $items = array_map(static fn (array $item): ConstraintInterface => buildConstraint($item), $args['constraints']);
                $conjunctive = (bool) ($args['conjunctive'] ?? true);
                $c = new MultiConstraint($items, $conjunctive);
                if (array_key_exists('pretty', $args)) {
                    $c->setPrettyString($args['pretty'] === null ? null : (string) $args['pretty']);
                }
                return [
                    'string' => (string) $c,
                    'pretty' => $c->getPrettyString(),
                    'conjunctive' => $c->isConjunctive(),
                    'disjunctive' => $c->isDisjunctive(),
                    'lower_bound' => boundToArray($c->getLowerBound()),
                    'upper_bound' => boundToArray($c->getUpperBound()),
                ];
            })(),
            'multi_constraint.create' => (static function () use ($args): array {
                $items = array_map(static fn (array $item): ConstraintInterface => buildConstraint($item), $args['constraints']);
                $conjunctive = (bool) ($args['conjunctive'] ?? true);
                $c = MultiConstraint::create($items, $conjunctive);
                return [
                    'kind' => constraintKind($c),
                    'string' => (string) $c,
                    'lower_bound' => boundToArray($c->getLowerBound()),
                    'upper_bound' => boundToArray($c->getUpperBound()),
                ];
            })(),
            'bound.compare_to' => (new Bound((string) $args['a']['version'], (bool) $args['a']['inclusive']))
                ->compareTo(
                    new Bound((string) $args['b']['version'], (bool) $args['b']['inclusive']),
                    (string) $args['operator']
                ),
            'bound.info' => (static function () use ($args): array {
                $b = new Bound((string) $args['version'], (bool) $args['inclusive']);
                return [
                    'string' => (string) $b,
                    'is_zero' => $b->isZero(),
                    'is_positive_infinity' => $b->isPositiveInfinity(),
                ];
            })(),
            'compiling_matcher.match' => (static function () use ($args): bool {
                CompilingMatcher::clear();
                $c = buildConstraint($args['constraint']);
                $op = Constraint::getOperatorConstant((string) $args['operator']);
                $result = CompilingMatcher::match($c, $op, (string) $args['version']);
                CompilingMatcher::clear();
                return $result;
            })(),
            'constraint.compile' => buildConstraint($args['constraint'])
                ->compile(Constraint::getOperatorConstant((string) $args['operator'])),
            'intervals.get' => (static function () use ($args): array {
                Intervals::clear();
                $res = Intervals::get(buildConstraint($args['constraint']));
                $numeric = array_map(
                    static fn (Interval $iv): array => [
                        'start' => (string) $iv->getStart(),
                        'end' => (string) $iv->getEnd(),
                    ],
                    $res['numeric']
                );
                Intervals::clear();
                return [
                    'numeric' => $numeric,
                    'branches' => $res['branches'],
                ];
            })(),
            'intervals.compact_constraint' => (static function () use ($args): array {
                Intervals::clear();
                $c = Intervals::compactConstraint(buildConstraint($args['constraint']));
                Intervals::clear();
                return [
                    'kind' => constraintKind($c),
                    'string' => (string) $c,
                ];
            })(),
            'intervals.is_subset_of' => (static function () use ($args): bool {
                Intervals::clear();
                $res = Intervals::isSubsetOf(buildConstraint($args['candidate']), buildConstraint($args['constraint']));
                Intervals::clear();
                return $res;
            })(),
            'intervals.have_intersections' => (static function () use ($args): bool {
                Intervals::clear();
                $res = Intervals::haveIntersections(buildConstraint($args['a']), buildConstraint($args['b']));
                Intervals::clear();
                return $res;
            })(),
            default => throw new InvalidArgumentException("unknown fn {$case['fn']}"),
        };
        return ['ok' => $value];
    } catch (Throwable $e) {
        return [
            'err' => [
                'class' => get_class($e),
                'message' => $e->getMessage(),
            ],
        ];
    }
}
