use agent_collaboration_baseline::*;
use std::num::NonZeroU64;

use crate::cache_setup_inputs::*;

pub fn enrollment(generation: u64) -> CacheSetupEnrollment<'static> {
    CacheSetupEnrollment {
        id: "setup-reg",
        owner: OWNER,
        device: DEVICE,
        physical_id: PHYSICAL,
        registration_generation: NonZeroU64::new(generation).unwrap(),
        consent_generation: NonZeroU64::new(generation).unwrap(),
        registration_window: window(0, 600),
        consent_window: window(5, 600),
    }
}

pub struct RequestFixture {
    pub reader: FixtureCaller,
    pub reviewer: FixtureCaller,
    pub authority: [AppointmentAuthority; 2],
    pub enrollment: CacheSetupEnrollment<'static>,
    pub project: ProjectScope,
    pub case: CaseSpec,
    pub plan: CacheCandidatePlan,
    pub observation: SourceObservation,
}

impl RequestFixture {
    pub fn from_enrollment(authority: [AppointmentAuthority; 2]) -> Self {
        Self {
            reader: caller(RESEARCHER),
            reviewer: caller(REVIEWER),
            authority,
            enrollment: enrollment(1),
            project: project(),
            case: case(),
            plan: plan(),
            observation: observation(),
        }
    }

    pub fn setup(&self) -> CacheCandidateSetup<'_> {
        CacheCandidateSetup {
            enrollment: &self.enrollment,
            project: &self.project,
            case: &self.case,
            plan: &self.plan,
            observation: &self.observation,
            owner_read_grant: OWNER_GRANT,
            researcher: CacheSetupReader {
                actor: &self.reader,
                appointment: &self.authority[0],
                read_grant: RESEARCH_GRANT,
            },
            reviewer: CacheSetupReader {
                actor: &self.reviewer,
                appointment: &self.authority[1],
                read_grant: REVIEW_GRANT,
            },
        }
    }

    pub fn run(
        &self,
        ledger: &mut Ledger,
        offset: i64,
    ) -> Result<CacheCandidateSetupReceipt, Error> {
        ledger.setup_cache_candidate(&caller(OWNER), &caller(PUBLISHER), &self.setup(), || {
            UNIX + offset
        })
    }
}
