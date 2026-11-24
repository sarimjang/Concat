# M2 retime revision packet — independent planning

User 2026-11-21 approved complete VISUAL module retiming, replacing M3's proposed refusal exception. Read contract-v2.md and amendments/A-20261121-module-retime.md, BOUNDARIES a7/family rows/e9, reviewed/M0/M1, and historical reviewed/M2 (inclruntime-profile-v1.md). Read current activeM2/M3 onlyasoldproposals underrevision. DoNOTreadoldcandidate/parent-review/criticoutputs orothernewcandidates.

Scope: positive bounded constant speed and smooth positive speed curves forentirevisualmodule; parent/childmoduleTimeMap composition drivesvideo/text/shape-mask/motion together, editablegraph remains. M3 mustfulfilexisting Linked lanes follow main lane semantics usingengine/project retime maps, notskip/refusejustbecausemodule. Needclear authoredmoduleContentSpan vsoutputduration vsmoduleTime/modulePhase; don'tredefineexistingclipFraction or handwritemedia sourceStart+speed shortcut.

Notimplicitlyincluded:audio/preservepitch,reverse,freeze,nonmonotonic/unboundedmaps,opticalflow,shutterblur,globalnonmoduletime-gridpolicy. Userapprovedplanningonly,no implementation.

Criticaldeliverables: exactconstant/speedcurve mathandnormalization policy, forward/inverse map composition/order withidentity/half-open boundaries, sourcecoveredspan versusduration changes, nestedclock semantics, sourceFPS/VFR/PTS selection contract forslowmotionwithoutclaiminginterpolation, deterministicpreview/export sampling/cache identities/resourcebounds, editing/remapping/linkage handoff toM3. ExplicitlystatewhicholdM2profile/node assumptionsaresuperseded,newversioneddescriptorsorprofilecompatibility; preserveM1node-v1schemasorrequestexplicitamendmentifimpossible. HistoricalM2notimplemented,butcannot silentlyreinterpretpinnedsemantics.

Readactualsource: concat-core/src/retime.rs,timeline.rs,animate.rs;concat-project/src/speed.rs,source_map.rs,commands/linked_retime.rs; relevantpreview/export sample/decoder code; docs/research/2026-11-18-time-grid/REPORT.md andclip-timing/time-mapping specs. Needfactsnotarbitrarytimequantization. ExistingM2isolation/alpha/strictresources/atomicartifacts/cleanupcontractsremain.

ReturnconcisecompleteSpectra-shaped AMENDMENT candidate (notfullcopy): Why/What/Owns/References/Non-goals/Impact;concretedesign+alternatives;3causalchainswithfalsifiers;Englishrequirements/scenariosincl8secondmodule2x→4seconds,internal2s→output1s,curveandnestedcases;boundedM2taskrevisions<=15; exactM0/M1/M2/M3/M4/M5impact/approvalneeds. Read-only,noedits/Cargo/git/network/app/realdata. Parentintegratesall3thenfreshcritic.
