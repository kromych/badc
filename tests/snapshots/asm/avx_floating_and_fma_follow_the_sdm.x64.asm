
avx_floating_and_fma_follow_the_sdm.x64:	file format elf64-x86-64

Disassembly of section .text:

<_start>:
               	xorl	%ebp, %ebp
               	movq	%rsp, %rdi
               	movl	$<entry_off>, %esi
               	callq	<addr>
               	ud2
               	int3
               	int3
               	int3
               	int3
               	int3
               	int3
               	int3
               	int3
               	int3
               	int3
               	int3
               	int3
               	int3
               	int3
               	int3

<fnv>:
               	xorl	%eax, %eax
               	movabsq	$0x100000001b3, %rcx    # imm = 0x100000001B3
               	cmpl	%edx, %eax
               	jge	<addr>
               	movzbq	%cs:(%rsi,%rax), %r8
               	xorq	%r8, %rdi
               	imulq	%rcx, %rdi
               	incq	%rax
               	cmpl	%edx, %eax
               	jl	<addr>
               	movq	%rdi, %rax
               	retq

<arith>:
               	pushq	%rbp
               	movq	%rsp, %rbp
               	subq	$0x1b0, %rsp            # imm = 0x1B0
               	subq	$0xc0, %rsp
               	andq	$-0x20, %rsp
               	vmovups	%ymm0, -0x150(%rbp)
               	vmovups	%ymm1, -0x190(%rbp)
               	vmovups	%ymm2, -0x170(%rbp)
               	vmovups	%ymm3, -0x1b0(%rbp)
               	movl	$0x3d, %edi
               	vzeroupper
               	callq	<addr>
               	vmovups	-0x150(%rbp), %ymm0
               	vmovdqa	%xmm0, %xmm2
               	vmovups	-0x190(%rbp), %ymm1
               	vmovdqa	%xmm1, %xmm3
               	vaddps	%xmm3, %xmm2, %xmm2
               	vextracti128	$0x1, %ymm0, %xmm0
               	vextracti128	$0x1, %ymm1, %xmm1
               	vaddps	%xmm1, %xmm0, %xmm0
               	vmovdqa	%xmm2, %xmm1
               	vinserti128	$0x1, %xmm0, %ymm1, %ymm0
               	vmovups	%ymm0, (%rsp)
               	movq	<rip>, %rcx # <addr>
               	movabsq	$0x100000001b3, %rsi    # imm = 0x100000001B3
               	xorl	%eax, %eax
               	movzbq	(%rsp,%rax), %rdi
               	xorq	%rdi, %rcx
               	imulq	%rsi, %rcx
               	incq	%rax
               	cmpl	$0x20, %eax
               	jl	<addr>
               	movq	%rcx, <rip> # <addr>
               	vmovups	-0x150(%rbp), %ymm0
               	vmovdqa	%xmm0, %xmm2
               	vmovups	-0x190(%rbp), %ymm1
               	vmovdqa	%xmm1, %xmm3
               	vsubps	%xmm3, %xmm2, %xmm2
               	vextracti128	$0x1, %ymm0, %xmm0
               	vextracti128	$0x1, %ymm1, %xmm1
               	vsubps	%xmm1, %xmm0, %xmm0
               	vmovdqa	%xmm2, %xmm1
               	vinserti128	$0x1, %xmm0, %ymm1, %ymm0
               	vmovups	%ymm0, (%rsp)
               	movq	<rip>, %rcx # <addr>
               	movabsq	$0x100000001b3, %rsi    # imm = 0x100000001B3
               	xorl	%eax, %eax
               	movzbq	(%rsp,%rax), %rdi
               	xorq	%rdi, %rcx
               	imulq	%rsi, %rcx
               	incq	%rax
               	cmpl	$0x20, %eax
               	jl	<addr>
               	movq	%rcx, <rip> # <addr>
               	vmovups	-0x150(%rbp), %ymm0
               	vmovdqa	%xmm0, %xmm2
               	vmovups	-0x190(%rbp), %ymm1
               	vmovdqa	%xmm1, %xmm3
               	vmulps	%xmm3, %xmm2, %xmm2
               	vextracti128	$0x1, %ymm0, %xmm0
               	vextracti128	$0x1, %ymm1, %xmm1
               	vmulps	%xmm1, %xmm0, %xmm0
               	vmovdqa	%xmm2, %xmm1
               	vinserti128	$0x1, %xmm0, %ymm1, %ymm0
               	vmovups	%ymm0, (%rsp)
               	movq	<rip>, %rcx # <addr>
               	movabsq	$0x100000001b3, %rsi    # imm = 0x100000001B3
               	xorl	%eax, %eax
               	movzbq	(%rsp,%rax), %rdi
               	xorq	%rdi, %rcx
               	imulq	%rsi, %rcx
               	incq	%rax
               	cmpl	$0x20, %eax
               	jl	<addr>
               	movq	%rcx, <rip> # <addr>
               	vmovups	-0x150(%rbp), %ymm0
               	vmovdqa	%xmm0, %xmm2
               	vmovups	-0x190(%rbp), %ymm1
               	vmovdqa	%xmm1, %xmm3
               	vdivps	%xmm3, %xmm2, %xmm2
               	vextracti128	$0x1, %ymm0, %xmm0
               	vextracti128	$0x1, %ymm1, %xmm1
               	vdivps	%xmm1, %xmm0, %xmm0
               	vmovdqa	%xmm2, %xmm1
               	vinserti128	$0x1, %xmm0, %ymm1, %ymm0
               	vmovups	%ymm0, (%rsp)
               	movq	<rip>, %rcx # <addr>
               	movabsq	$0x100000001b3, %rsi    # imm = 0x100000001B3
               	xorl	%eax, %eax
               	movzbq	(%rsp,%rax), %rdi
               	xorq	%rdi, %rcx
               	imulq	%rsi, %rcx
               	incq	%rax
               	cmpl	$0x20, %eax
               	jl	<addr>
               	movq	%rcx, <rip> # <addr>
               	vmovups	-0x150(%rbp), %ymm0
               	vmovdqa	%xmm0, %xmm2
               	vmovups	-0x190(%rbp), %ymm1
               	vmovdqa	%xmm1, %xmm3
               	vminps	%xmm3, %xmm2, %xmm2
               	vextracti128	$0x1, %ymm0, %xmm0
               	vextracti128	$0x1, %ymm1, %xmm1
               	vminps	%xmm1, %xmm0, %xmm0
               	vmovdqa	%xmm2, %xmm1
               	vinserti128	$0x1, %xmm0, %ymm1, %ymm0
               	vmovups	%ymm0, (%rsp)
               	movq	<rip>, %rcx # <addr>
               	movabsq	$0x100000001b3, %rsi    # imm = 0x100000001B3
               	xorl	%eax, %eax
               	movzbq	(%rsp,%rax), %rdi
               	xorq	%rdi, %rcx
               	imulq	%rsi, %rcx
               	incq	%rax
               	cmpl	$0x20, %eax
               	jl	<addr>
               	movq	%rcx, <rip> # <addr>
               	vmovups	-0x150(%rbp), %ymm0
               	vmovdqa	%xmm0, %xmm2
               	vmovups	-0x190(%rbp), %ymm1
               	vmovdqa	%xmm1, %xmm3
               	vmaxps	%xmm3, %xmm2, %xmm2
               	vextracti128	$0x1, %ymm0, %xmm0
               	vextracti128	$0x1, %ymm1, %xmm1
               	vmaxps	%xmm1, %xmm0, %xmm0
               	vmovdqa	%xmm2, %xmm1
               	vinserti128	$0x1, %xmm0, %ymm1, %ymm0
               	vmovups	%ymm0, (%rsp)
               	movq	<rip>, %rcx # <addr>
               	movabsq	$0x100000001b3, %rsi    # imm = 0x100000001B3
               	xorl	%eax, %eax
               	movzbq	(%rsp,%rax), %rdi
               	xorq	%rdi, %rcx
               	imulq	%rsi, %rcx
               	incq	%rax
               	cmpl	$0x20, %eax
               	jl	<addr>
               	movq	%rcx, <rip> # <addr>
               	vmovups	-0x150(%rbp), %ymm0
               	vmovdqa	%xmm0, %xmm1
               	vsqrtps	%xmm1, %xmm1
               	vextracti128	$0x1, %ymm0, %xmm0
               	vsqrtps	%xmm0, %xmm0
               	vmovdqa	%xmm1, %xmm1
               	vinserti128	$0x1, %xmm0, %ymm1, %ymm0
               	vmovups	%ymm0, (%rsp)
               	movq	<rip>, %rcx # <addr>
               	movabsq	$0x100000001b3, %rsi    # imm = 0x100000001B3
               	xorl	%eax, %eax
               	movzbq	(%rsp,%rax), %rdi
               	xorq	%rdi, %rcx
               	imulq	%rsi, %rcx
               	incq	%rax
               	cmpl	$0x20, %eax
               	jl	<addr>
               	movq	%rcx, <rip> # <addr>
               	vmovups	-0x150(%rbp), %ymm2
               	vmovdqa	%xmm2, %xmm0
               	vmovups	-0x190(%rbp), %ymm3
               	vmovdqa	%xmm3, %xmm1
               	vmovaps	%xmm0, %xmm4
               	vmovaps	%xmm1, %xmm5
               	vsubss	%xmm5, %xmm4, %xmm4
               	vpermilps	$0x1, %xmm0, %xmm5 # xmm5 = xmm0[1,0,0,0]
               	vpermilps	$0x1, %xmm1, %xmm6 # xmm6 = xmm1[1,0,0,0]
               	vaddss	%xmm6, %xmm5, %xmm5
               	vinsertps	$0x10, %xmm5, %xmm4, %xmm4 # xmm4 = xmm4[0],xmm5[0],xmm4[2,3]
               	vpermilps	$0x2, %xmm0, %xmm5 # xmm5 = xmm0[2,0,0,0]
               	vpermilps	$0x2, %xmm1, %xmm6 # xmm6 = xmm1[2,0,0,0]
               	vsubss	%xmm6, %xmm5, %xmm5
               	vinsertps	$0x20, %xmm5, %xmm4, %xmm4 # xmm4 = xmm4[0,1],xmm5[0],xmm4[3]
               	vpermilps	$0x3, %xmm0, %xmm0 # xmm0 = xmm0[3,0,0,0]
               	vpermilps	$0x3, %xmm1, %xmm1 # xmm1 = xmm1[3,0,0,0]
               	vaddss	%xmm1, %xmm0, %xmm0
               	vinsertps	$0x30, %xmm0, %xmm4, %xmm4 # xmm4 = xmm4[0,1,2],xmm0[0]
               	vextracti128	$0x1, %ymm2, %xmm0
               	vextracti128	$0x1, %ymm3, %xmm1
               	vmovaps	%xmm0, %xmm2
               	vmovaps	%xmm1, %xmm3
               	vsubss	%xmm3, %xmm2, %xmm2
               	vpermilps	$0x1, %xmm0, %xmm3 # xmm3 = xmm0[1,0,0,0]
               	vpermilps	$0x1, %xmm1, %xmm5 # xmm5 = xmm1[1,0,0,0]
               	vaddss	%xmm5, %xmm3, %xmm3
               	vinsertps	$0x10, %xmm3, %xmm2, %xmm2 # xmm2 = xmm2[0],xmm3[0],xmm2[2,3]
               	vpermilps	$0x2, %xmm0, %xmm3 # xmm3 = xmm0[2,0,0,0]
               	vpermilps	$0x2, %xmm1, %xmm5 # xmm5 = xmm1[2,0,0,0]
               	vsubss	%xmm5, %xmm3, %xmm3
               	vinsertps	$0x20, %xmm3, %xmm2, %xmm2 # xmm2 = xmm2[0,1],xmm3[0],xmm2[3]
               	vpermilps	$0x3, %xmm0, %xmm0 # xmm0 = xmm0[3,0,0,0]
               	vpermilps	$0x3, %xmm1, %xmm1 # xmm1 = xmm1[3,0,0,0]
               	vaddss	%xmm1, %xmm0, %xmm0
               	vinsertps	$0x30, %xmm0, %xmm2, %xmm0 # xmm0 = xmm2[0,1,2],xmm0[0]
               	vmovdqa	%xmm4, %xmm1
               	vinserti128	$0x1, %xmm0, %ymm1, %ymm0
               	vmovups	%ymm0, (%rsp)
               	movq	<rip>, %rcx # <addr>
               	movabsq	$0x100000001b3, %rsi    # imm = 0x100000001B3
               	xorl	%eax, %eax
               	movzbq	(%rsp,%rax), %rdi
               	xorq	%rdi, %rcx
               	imulq	%rsi, %rcx
               	incq	%rax
               	cmpl	$0x20, %eax
               	jl	<addr>
               	movq	%rcx, <rip> # <addr>
               	vmovups	-0x150(%rbp), %ymm2
               	vmovdqa	%xmm2, %xmm0
               	vmovups	-0x190(%rbp), %ymm3
               	vmovdqa	%xmm3, %xmm1
               	vmovaps	%xmm0, %xmm4
               	vpermilps	$0x1, %xmm0, %xmm5 # xmm5 = xmm0[1,0,0,0]
               	vaddss	%xmm5, %xmm4, %xmm4
               	vpermilps	$0x2, %xmm0, %xmm5 # xmm5 = xmm0[2,0,0,0]
               	vpermilps	$0x3, %xmm0, %xmm0 # xmm0 = xmm0[3,0,0,0]
               	vaddss	%xmm0, %xmm5, %xmm0
               	vinsertps	$0x10, %xmm0, %xmm4, %xmm0 # xmm0 = xmm4[0],xmm0[0],xmm4[2,3]
               	vmovaps	%xmm1, %xmm4
               	vpermilps	$0x1, %xmm1, %xmm5 # xmm5 = xmm1[1,0,0,0]
               	vaddss	%xmm5, %xmm4, %xmm4
               	vinsertps	$0x20, %xmm4, %xmm0, %xmm0 # xmm0 = xmm0[0,1],xmm4[0],xmm0[3]
               	vpermilps	$0x2, %xmm1, %xmm4 # xmm4 = xmm1[2,0,0,0]
               	vpermilps	$0x3, %xmm1, %xmm1 # xmm1 = xmm1[3,0,0,0]
               	vaddss	%xmm1, %xmm4, %xmm1
               	vinsertps	$0x30, %xmm1, %xmm0, %xmm4 # xmm4 = xmm0[0,1,2],xmm1[0]
               	vextracti128	$0x1, %ymm2, %xmm0
               	vextracti128	$0x1, %ymm3, %xmm1
               	vmovaps	%xmm0, %xmm2
               	vpermilps	$0x1, %xmm0, %xmm3 # xmm3 = xmm0[1,0,0,0]
               	vaddss	%xmm3, %xmm2, %xmm2
               	vpermilps	$0x2, %xmm0, %xmm3 # xmm3 = xmm0[2,0,0,0]
               	vpermilps	$0x3, %xmm0, %xmm0 # xmm0 = xmm0[3,0,0,0]
               	vaddss	%xmm0, %xmm3, %xmm0
               	vinsertps	$0x10, %xmm0, %xmm2, %xmm0 # xmm0 = xmm2[0],xmm0[0],xmm2[2,3]
               	vmovaps	%xmm1, %xmm2
               	vpermilps	$0x1, %xmm1, %xmm3 # xmm3 = xmm1[1,0,0,0]
               	vaddss	%xmm3, %xmm2, %xmm2
               	vinsertps	$0x20, %xmm2, %xmm0, %xmm0 # xmm0 = xmm0[0,1],xmm2[0],xmm0[3]
               	vpermilps	$0x2, %xmm1, %xmm2 # xmm2 = xmm1[2,0,0,0]
               	vpermilps	$0x3, %xmm1, %xmm1 # xmm1 = xmm1[3,0,0,0]
               	vaddss	%xmm1, %xmm2, %xmm1
               	vinsertps	$0x30, %xmm1, %xmm0, %xmm0 # xmm0 = xmm0[0,1,2],xmm1[0]
               	vmovdqa	%xmm4, %xmm1
               	vinserti128	$0x1, %xmm0, %ymm1, %ymm0
               	vmovups	%ymm0, (%rsp)
               	movq	<rip>, %rcx # <addr>
               	movabsq	$0x100000001b3, %rsi    # imm = 0x100000001B3
               	xorl	%eax, %eax
               	movzbq	(%rsp,%rax), %rdi
               	xorq	%rdi, %rcx
               	imulq	%rsi, %rcx
               	incq	%rax
               	cmpl	$0x20, %eax
               	jl	<addr>
               	movq	%rcx, <rip> # <addr>
               	vmovups	-0x150(%rbp), %ymm2
               	vmovdqa	%xmm2, %xmm0
               	vmovups	-0x190(%rbp), %ymm3
               	vmovdqa	%xmm3, %xmm1
               	vmovaps	%xmm0, %xmm4
               	vpermilps	$0x1, %xmm0, %xmm5 # xmm5 = xmm0[1,0,0,0]
               	vsubss	%xmm5, %xmm4, %xmm4
               	vpermilps	$0x2, %xmm0, %xmm5 # xmm5 = xmm0[2,0,0,0]
               	vpermilps	$0x3, %xmm0, %xmm0 # xmm0 = xmm0[3,0,0,0]
               	vsubss	%xmm0, %xmm5, %xmm5
               	vinsertps	$0x10, %xmm5, %xmm4, %xmm0 # xmm0 = xmm4[0],xmm5[0],xmm4[2,3]
               	vmovaps	%xmm1, %xmm4
               	vpermilps	$0x1, %xmm1, %xmm5 # xmm5 = xmm1[1,0,0,0]
               	vsubss	%xmm5, %xmm4, %xmm4
               	vinsertps	$0x20, %xmm4, %xmm0, %xmm0 # xmm0 = xmm0[0,1],xmm4[0],xmm0[3]
               	vpermilps	$0x2, %xmm1, %xmm4 # xmm4 = xmm1[2,0,0,0]
               	vpermilps	$0x3, %xmm1, %xmm1 # xmm1 = xmm1[3,0,0,0]
               	vsubss	%xmm1, %xmm4, %xmm4
               	vinsertps	$0x30, %xmm4, %xmm0, %xmm4 # xmm4 = xmm0[0,1,2],xmm4[0]
               	vextracti128	$0x1, %ymm2, %xmm0
               	vextracti128	$0x1, %ymm3, %xmm1
               	vmovaps	%xmm0, %xmm2
               	vpermilps	$0x1, %xmm0, %xmm3 # xmm3 = xmm0[1,0,0,0]
               	vsubss	%xmm3, %xmm2, %xmm2
               	vpermilps	$0x2, %xmm0, %xmm3 # xmm3 = xmm0[2,0,0,0]
               	vpermilps	$0x3, %xmm0, %xmm0 # xmm0 = xmm0[3,0,0,0]
               	vsubss	%xmm0, %xmm3, %xmm3
               	vinsertps	$0x10, %xmm3, %xmm2, %xmm0 # xmm0 = xmm2[0],xmm3[0],xmm2[2,3]
               	vmovaps	%xmm1, %xmm2
               	vpermilps	$0x1, %xmm1, %xmm3 # xmm3 = xmm1[1,0,0,0]
               	vsubss	%xmm3, %xmm2, %xmm2
               	vinsertps	$0x20, %xmm2, %xmm0, %xmm0 # xmm0 = xmm0[0,1],xmm2[0],xmm0[3]
               	vpermilps	$0x2, %xmm1, %xmm2 # xmm2 = xmm1[2,0,0,0]
               	vpermilps	$0x3, %xmm1, %xmm1 # xmm1 = xmm1[3,0,0,0]
               	vsubss	%xmm1, %xmm2, %xmm2
               	vinsertps	$0x30, %xmm2, %xmm0, %xmm0 # xmm0 = xmm0[0,1,2],xmm2[0]
               	vmovdqa	%xmm4, %xmm1
               	vinserti128	$0x1, %xmm0, %ymm1, %ymm0
               	vmovups	%ymm0, (%rsp)
               	movq	<rip>, %rcx # <addr>
               	movabsq	$0x100000001b3, %rsi    # imm = 0x100000001B3
               	xorl	%eax, %eax
               	movzbq	(%rsp,%rax), %rdi
               	xorq	%rdi, %rcx
               	imulq	%rsi, %rcx
               	incq	%rax
               	cmpl	$0x20, %eax
               	jl	<addr>
               	movq	%rcx, <rip> # <addr>
               	movl	$0x3d, %edi
               	vzeroupper
               	callq	<addr>
               	movl	%eax, %ecx
               	andl	$0x1, %ecx
               	testl	%ecx, %ecx
               	sete	%cl
               	movzbq	%cl, %rcx
               	testl	%ecx, %ecx
               	sete	%cl
               	movzbq	%cl, %rcx
               	movl	%eax, %edx
               	andl	$0x4, %edx
               	testl	%edx, %edx
               	sete	%dl
               	movzbq	%dl, %rdx
               	testl	%edx, %edx
               	sete	%dl
               	movzbq	%dl, %rdx
               	shll	%edx
               	orl	%edx, %ecx
               	movl	%eax, %edx
               	andl	$0x8, %edx
               	testl	%edx, %edx
               	sete	%dl
               	movzbq	%dl, %rdx
               	testl	%edx, %edx
               	sete	%dl
               	movzbq	%dl, %rdx
               	shll	$0x2, %edx
               	orl	%edx, %ecx
               	movl	%eax, %edx
               	andl	$0x10, %edx
               	testl	%edx, %edx
               	sete	%dl
               	movzbq	%dl, %rdx
               	testl	%edx, %edx
               	sete	%dl
               	movzbq	%dl, %rdx
               	shll	$0x3, %edx
               	orl	%edx, %ecx
               	andl	$0x20, %eax
               	testl	%eax, %eax
               	sete	%al
               	movzbq	%al, %rax
               	testl	%eax, %eax
               	sete	%al
               	movzbq	%al, %rax
               	shll	$0x4, %eax
               	orl	%eax, %ecx
               	movl	%ecx, -0x128(%rbp)
               	movq	<rip>, %rcx # <addr>
               	movabsq	$0x100000001b3, %rsi    # imm = 0x100000001B3
               	xorl	%eax, %eax
               	movzbq	-0x128(%rbp,%rax), %rdi
               	xorq	%rdi, %rcx
               	imulq	%rsi, %rcx
               	incq	%rax
               	cmpl	$0x4, %eax
               	jl	<addr>
               	movq	%rcx, <rip> # <addr>
               	movl	$0x3d, %edi
               	vzeroupper
               	callq	<addr>
               	vmovups	-0x170(%rbp), %ymm0
               	vmovdqa	%xmm0, %xmm2
               	vmovups	-0x1b0(%rbp), %ymm1
               	vmovdqa	%xmm1, %xmm3
               	vaddpd	%xmm3, %xmm2, %xmm2
               	vextracti128	$0x1, %ymm0, %xmm0
               	vextracti128	$0x1, %ymm1, %xmm1
               	vaddpd	%xmm1, %xmm0, %xmm0
               	vmovdqa	%xmm2, %xmm1
               	vinserti128	$0x1, %xmm0, %ymm1, %ymm0
               	vmovups	%ymm0, (%rsp)
               	movq	<rip>, %rcx # <addr>
               	movabsq	$0x100000001b3, %rsi    # imm = 0x100000001B3
               	xorl	%eax, %eax
               	movzbq	(%rsp,%rax), %rdi
               	xorq	%rdi, %rcx
               	imulq	%rsi, %rcx
               	incq	%rax
               	cmpl	$0x20, %eax
               	jl	<addr>
               	movq	%rcx, <rip> # <addr>
               	vmovups	-0x170(%rbp), %ymm0
               	vmovdqa	%xmm0, %xmm2
               	vmovups	-0x1b0(%rbp), %ymm1
               	vmovdqa	%xmm1, %xmm3
               	vsubpd	%xmm3, %xmm2, %xmm2
               	vextracti128	$0x1, %ymm0, %xmm0
               	vextracti128	$0x1, %ymm1, %xmm1
               	vsubpd	%xmm1, %xmm0, %xmm0
               	vmovdqa	%xmm2, %xmm1
               	vinserti128	$0x1, %xmm0, %ymm1, %ymm0
               	vmovups	%ymm0, (%rsp)
               	movq	<rip>, %rcx # <addr>
               	movabsq	$0x100000001b3, %rsi    # imm = 0x100000001B3
               	xorl	%eax, %eax
               	movzbq	(%rsp,%rax), %rdi
               	xorq	%rdi, %rcx
               	imulq	%rsi, %rcx
               	incq	%rax
               	cmpl	$0x20, %eax
               	jl	<addr>
               	movq	%rcx, <rip> # <addr>
               	vmovups	-0x170(%rbp), %ymm0
               	vmovdqa	%xmm0, %xmm2
               	vmovups	-0x1b0(%rbp), %ymm1
               	vmovdqa	%xmm1, %xmm3
               	vmulpd	%xmm3, %xmm2, %xmm2
               	vextracti128	$0x1, %ymm0, %xmm0
               	vextracti128	$0x1, %ymm1, %xmm1
               	vmulpd	%xmm1, %xmm0, %xmm0
               	vmovdqa	%xmm2, %xmm1
               	vinserti128	$0x1, %xmm0, %ymm1, %ymm0
               	vmovups	%ymm0, (%rsp)
               	movq	<rip>, %rcx # <addr>
               	movabsq	$0x100000001b3, %rsi    # imm = 0x100000001B3
               	xorl	%eax, %eax
               	movzbq	(%rsp,%rax), %rdi
               	xorq	%rdi, %rcx
               	imulq	%rsi, %rcx
               	incq	%rax
               	cmpl	$0x20, %eax
               	jl	<addr>
               	movq	%rcx, <rip> # <addr>
               	vmovups	-0x170(%rbp), %ymm0
               	vmovdqa	%xmm0, %xmm2
               	vmovups	-0x1b0(%rbp), %ymm1
               	vmovdqa	%xmm1, %xmm3
               	vdivpd	%xmm3, %xmm2, %xmm2
               	vextracti128	$0x1, %ymm0, %xmm0
               	vextracti128	$0x1, %ymm1, %xmm1
               	vdivpd	%xmm1, %xmm0, %xmm0
               	vmovdqa	%xmm2, %xmm1
               	vinserti128	$0x1, %xmm0, %ymm1, %ymm0
               	vmovups	%ymm0, (%rsp)
               	movq	<rip>, %rcx # <addr>
               	movabsq	$0x100000001b3, %rsi    # imm = 0x100000001B3
               	xorl	%eax, %eax
               	movzbq	(%rsp,%rax), %rdi
               	xorq	%rdi, %rcx
               	imulq	%rsi, %rcx
               	incq	%rax
               	cmpl	$0x20, %eax
               	jl	<addr>
               	movq	%rcx, <rip> # <addr>
               	vmovups	-0x170(%rbp), %ymm0
               	vmovdqa	%xmm0, %xmm2
               	vmovups	-0x1b0(%rbp), %ymm1
               	vmovdqa	%xmm1, %xmm3
               	vminpd	%xmm3, %xmm2, %xmm2
               	vextracti128	$0x1, %ymm0, %xmm0
               	vextracti128	$0x1, %ymm1, %xmm1
               	vminpd	%xmm1, %xmm0, %xmm0
               	vmovdqa	%xmm2, %xmm1
               	vinserti128	$0x1, %xmm0, %ymm1, %ymm0
               	vmovups	%ymm0, (%rsp)
               	movq	<rip>, %rcx # <addr>
               	movabsq	$0x100000001b3, %rsi    # imm = 0x100000001B3
               	xorl	%eax, %eax
               	movzbq	(%rsp,%rax), %rdi
               	xorq	%rdi, %rcx
               	imulq	%rsi, %rcx
               	incq	%rax
               	cmpl	$0x20, %eax
               	jl	<addr>
               	movq	%rcx, <rip> # <addr>
               	vmovups	-0x170(%rbp), %ymm0
               	vmovdqa	%xmm0, %xmm2
               	vmovups	-0x1b0(%rbp), %ymm1
               	vmovdqa	%xmm1, %xmm3
               	vmaxpd	%xmm3, %xmm2, %xmm2
               	vextracti128	$0x1, %ymm0, %xmm0
               	vextracti128	$0x1, %ymm1, %xmm1
               	vmaxpd	%xmm1, %xmm0, %xmm0
               	vmovdqa	%xmm2, %xmm1
               	vinserti128	$0x1, %xmm0, %ymm1, %ymm0
               	vmovups	%ymm0, (%rsp)
               	movq	<rip>, %rcx # <addr>
               	movabsq	$0x100000001b3, %rsi    # imm = 0x100000001B3
               	xorl	%eax, %eax
               	movzbq	(%rsp,%rax), %rdi
               	xorq	%rdi, %rcx
               	imulq	%rsi, %rcx
               	incq	%rax
               	cmpl	$0x20, %eax
               	jl	<addr>
               	movq	%rcx, <rip> # <addr>
               	vmovups	-0x170(%rbp), %ymm0
               	vmovdqa	%xmm0, %xmm1
               	vsqrtpd	%xmm1, %xmm1
               	vextracti128	$0x1, %ymm0, %xmm0
               	vsqrtpd	%xmm0, %xmm0
               	vmovdqa	%xmm1, %xmm1
               	vinserti128	$0x1, %xmm0, %ymm1, %ymm0
               	vmovups	%ymm0, (%rsp)
               	movq	<rip>, %rcx # <addr>
               	movabsq	$0x100000001b3, %rsi    # imm = 0x100000001B3
               	xorl	%eax, %eax
               	movzbq	(%rsp,%rax), %rdi
               	xorq	%rdi, %rcx
               	imulq	%rsi, %rcx
               	incq	%rax
               	cmpl	$0x20, %eax
               	jl	<addr>
               	movq	%rcx, <rip> # <addr>
               	vmovups	-0x170(%rbp), %ymm0
               	vmovdqa	%xmm0, %xmm1
               	vmovups	-0x1b0(%rbp), %ymm2
               	vmovdqa	%xmm2, %xmm3
               	vmovapd	%xmm1, %xmm4
               	vmovapd	%xmm3, %xmm5
               	vsubsd	%xmm5, %xmm4, %xmm4
               	vpermilpd	$0x1, %xmm1, %xmm1 # xmm1 = xmm1[1,0]
               	vpermilpd	$0x1, %xmm3, %xmm3 # xmm3 = xmm3[1,0]
               	vaddsd	%xmm3, %xmm1, %xmm1
               	vunpcklpd	%xmm1, %xmm4, %xmm3 # xmm3 = xmm4[0],xmm1[0]
               	vextracti128	$0x1, %ymm0, %xmm0
               	vextracti128	$0x1, %ymm2, %xmm1
               	vmovapd	%xmm0, %xmm2
               	vmovapd	%xmm1, %xmm4
               	vsubsd	%xmm4, %xmm2, %xmm2
               	vpermilpd	$0x1, %xmm0, %xmm0 # xmm0 = xmm0[1,0]
               	vpermilpd	$0x1, %xmm1, %xmm1 # xmm1 = xmm1[1,0]
               	vaddsd	%xmm1, %xmm0, %xmm0
               	vunpcklpd	%xmm0, %xmm2, %xmm0 # xmm0 = xmm2[0],xmm0[0]
               	vmovdqa	%xmm3, %xmm1
               	vinserti128	$0x1, %xmm0, %ymm1, %ymm0
               	vmovups	%ymm0, (%rsp)
               	movq	<rip>, %rcx # <addr>
               	movabsq	$0x100000001b3, %rsi    # imm = 0x100000001B3
               	xorl	%eax, %eax
               	movzbq	(%rsp,%rax), %rdi
               	xorq	%rdi, %rcx
               	imulq	%rsi, %rcx
               	incq	%rax
               	cmpl	$0x20, %eax
               	jl	<addr>
               	movq	%rcx, <rip> # <addr>
               	vmovups	-0x170(%rbp), %ymm0
               	vmovdqa	%xmm0, %xmm1
               	vmovups	-0x1b0(%rbp), %ymm2
               	vmovdqa	%xmm2, %xmm3
               	vmovapd	%xmm1, %xmm4
               	vpermilpd	$0x1, %xmm1, %xmm1 # xmm1 = xmm1[1,0]
               	vaddsd	%xmm1, %xmm4, %xmm1
               	vmovapd	%xmm3, %xmm4
               	vpermilpd	$0x1, %xmm3, %xmm3 # xmm3 = xmm3[1,0]
               	vaddsd	%xmm3, %xmm4, %xmm3
               	vunpcklpd	%xmm3, %xmm1, %xmm3 # xmm3 = xmm1[0],xmm3[0]
               	vextracti128	$0x1, %ymm0, %xmm0
               	vextracti128	$0x1, %ymm2, %xmm1
               	vmovapd	%xmm0, %xmm2
               	vpermilpd	$0x1, %xmm0, %xmm0 # xmm0 = xmm0[1,0]
               	vaddsd	%xmm0, %xmm2, %xmm0
               	vmovapd	%xmm1, %xmm2
               	vpermilpd	$0x1, %xmm1, %xmm1 # xmm1 = xmm1[1,0]
               	vaddsd	%xmm1, %xmm2, %xmm1
               	vunpcklpd	%xmm1, %xmm0, %xmm0 # xmm0 = xmm0[0],xmm1[0]
               	vmovdqa	%xmm3, %xmm1
               	vinserti128	$0x1, %xmm0, %ymm1, %ymm0
               	vmovups	%ymm0, (%rsp)
               	movq	<rip>, %rcx # <addr>
               	movabsq	$0x100000001b3, %rsi    # imm = 0x100000001B3
               	xorl	%eax, %eax
               	movzbq	(%rsp,%rax), %rdi
               	xorq	%rdi, %rcx
               	imulq	%rsi, %rcx
               	incq	%rax
               	cmpl	$0x20, %eax
               	jl	<addr>
               	movq	%rcx, <rip> # <addr>
               	vmovups	-0x170(%rbp), %ymm0
               	vmovdqa	%xmm0, %xmm1
               	vmovups	-0x1b0(%rbp), %ymm2
               	vmovdqa	%xmm2, %xmm3
               	vmovapd	%xmm1, %xmm4
               	vpermilpd	$0x1, %xmm1, %xmm1 # xmm1 = xmm1[1,0]
               	vsubsd	%xmm1, %xmm4, %xmm4
               	vmovq	%xmm4, %xmm1            # xmm1 = xmm4[0],zero
               	vmovapd	%xmm3, %xmm4
               	vpermilpd	$0x1, %xmm3, %xmm3 # xmm3 = xmm3[1,0]
               	vsubsd	%xmm3, %xmm4, %xmm4
               	vunpcklpd	%xmm4, %xmm1, %xmm3 # xmm3 = xmm1[0],xmm4[0]
               	vextracti128	$0x1, %ymm0, %xmm0
               	vextracti128	$0x1, %ymm2, %xmm1
               	vmovapd	%xmm0, %xmm2
               	vpermilpd	$0x1, %xmm0, %xmm0 # xmm0 = xmm0[1,0]
               	vsubsd	%xmm0, %xmm2, %xmm2
               	vmovq	%xmm2, %xmm0            # xmm0 = xmm2[0],zero
               	vmovapd	%xmm1, %xmm2
               	vpermilpd	$0x1, %xmm1, %xmm1 # xmm1 = xmm1[1,0]
               	vsubsd	%xmm1, %xmm2, %xmm2
               	vunpcklpd	%xmm2, %xmm0, %xmm0 # xmm0 = xmm0[0],xmm2[0]
               	vmovdqa	%xmm3, %xmm1
               	vinserti128	$0x1, %xmm0, %ymm1, %ymm0
               	vmovups	%ymm0, (%rsp)
               	movq	<rip>, %rcx # <addr>
               	movabsq	$0x100000001b3, %rsi    # imm = 0x100000001B3
               	xorl	%eax, %eax
               	movzbq	(%rsp,%rax), %rdi
               	xorq	%rdi, %rcx
               	imulq	%rsi, %rcx
               	incq	%rax
               	cmpl	$0x20, %eax
               	jl	<addr>
               	movq	%rcx, <rip> # <addr>
               	movl	$0x3d, %edi
               	vzeroupper
               	callq	<addr>
               	movl	%eax, %ecx
               	andl	$0x1, %ecx
               	testl	%ecx, %ecx
               	sete	%cl
               	movzbq	%cl, %rcx
               	testl	%ecx, %ecx
               	sete	%cl
               	movzbq	%cl, %rcx
               	movl	%eax, %edx
               	andl	$0x4, %edx
               	testl	%edx, %edx
               	sete	%dl
               	movzbq	%dl, %rdx
               	testl	%edx, %edx
               	sete	%dl
               	movzbq	%dl, %rdx
               	shll	%edx
               	orl	%edx, %ecx
               	movl	%eax, %edx
               	andl	$0x8, %edx
               	testl	%edx, %edx
               	sete	%dl
               	movzbq	%dl, %rdx
               	testl	%edx, %edx
               	sete	%dl
               	movzbq	%dl, %rdx
               	shll	$0x2, %edx
               	orl	%edx, %ecx
               	movl	%eax, %edx
               	andl	$0x10, %edx
               	testl	%edx, %edx
               	sete	%dl
               	movzbq	%dl, %rdx
               	testl	%edx, %edx
               	sete	%dl
               	movzbq	%dl, %rdx
               	shll	$0x3, %edx
               	orl	%edx, %ecx
               	andl	$0x20, %eax
               	testl	%eax, %eax
               	sete	%al
               	movzbq	%al, %rax
               	testl	%eax, %eax
               	sete	%al
               	movzbq	%al, %rax
               	shll	$0x4, %eax
               	orl	%eax, %ecx
               	movl	%ecx, -0x128(%rbp)
               	movq	<rip>, %rcx # <addr>
               	movabsq	$0x100000001b3, %rsi    # imm = 0x100000001B3
               	xorl	%eax, %eax
               	movzbq	-0x128(%rbp,%rax), %rdi
               	xorq	%rdi, %rcx
               	imulq	%rsi, %rcx
               	incq	%rax
               	cmpl	$0x4, %eax
               	jl	<addr>
               	movq	%rcx, <rip> # <addr>
               	movl	$0x3d, %edi
               	vzeroupper
               	callq	<addr>
               	vmovups	-0x150(%rbp), %ymm14
               	vmovups	-0x190(%rbp), %ymm15
               	vcmpeqps	%ymm15, %ymm14, %ymm0
               	vmovups	%ymm0, (%rsp)
               	movq	<rip>, %rcx # <addr>
               	movabsq	$0x100000001b3, %rsi    # imm = 0x100000001B3
               	xorl	%eax, %eax
               	movzbq	(%rsp,%rax), %rdi
               	xorq	%rdi, %rcx
               	imulq	%rsi, %rcx
               	incq	%rax
               	cmpl	$0x20, %eax
               	jl	<addr>
               	movq	%rcx, <rip> # <addr>
               	vmovups	-0x170(%rbp), %ymm14
               	vmovups	-0x1b0(%rbp), %ymm15
               	vcmpeqpd	%ymm15, %ymm14, %ymm0
               	vmovups	%ymm0, (%rsp)
               	movq	<rip>, %rcx # <addr>
               	movabsq	$0x100000001b3, %rsi    # imm = 0x100000001B3
               	xorl	%eax, %eax
               	movzbq	(%rsp,%rax), %rdi
               	xorq	%rdi, %rcx
               	imulq	%rsi, %rcx
               	incq	%rax
               	cmpl	$0x20, %eax
               	jl	<addr>
               	movq	%rcx, <rip> # <addr>
               	vmovdqu	-0x150(%rbp), %xmm0
               	vmovdqu	-0x190(%rbp), %xmm1
               	vcmpeqss	%xmm1, %xmm0, %xmm0
               	vmovups	%xmm0, (%rsp)
               	movq	<rip>, %rcx # <addr>
               	movabsq	$0x100000001b3, %rsi    # imm = 0x100000001B3
               	xorl	%eax, %eax
               	movzbq	(%rsp,%rax), %rdi
               	xorq	%rdi, %rcx
               	imulq	%rsi, %rcx
               	incq	%rax
               	cmpl	$0x10, %eax
               	jl	<addr>
               	movq	%rcx, <rip> # <addr>
               	vmovdqu	-0x170(%rbp), %xmm0
               	vmovdqu	-0x1b0(%rbp), %xmm1
               	vcmpeqsd	%xmm1, %xmm0, %xmm0
               	vmovups	%xmm0, (%rsp)
               	movq	<rip>, %rcx # <addr>
               	movabsq	$0x100000001b3, %rsi    # imm = 0x100000001B3
               	xorl	%eax, %eax
               	movzbq	(%rsp,%rax), %rdi
               	xorq	%rdi, %rcx
               	imulq	%rsi, %rcx
               	incq	%rax
               	cmpl	$0x10, %eax
               	jl	<addr>
               	movq	%rcx, <rip> # <addr>
               	movl	$0x3d, %edi
               	vzeroupper
               	callq	<addr>
               	movl	%eax, %ecx
               	andl	$0x1, %ecx
               	testl	%ecx, %ecx
               	sete	%cl
               	movzbq	%cl, %rcx
               	testl	%ecx, %ecx
               	sete	%cl
               	movzbq	%cl, %rcx
               	movl	%eax, %edx
               	andl	$0x4, %edx
               	testl	%edx, %edx
               	sete	%dl
               	movzbq	%dl, %rdx
               	testl	%edx, %edx
               	sete	%dl
               	movzbq	%dl, %rdx
               	shll	%edx
               	orl	%edx, %ecx
               	movl	%eax, %edx
               	andl	$0x8, %edx
               	testl	%edx, %edx
               	sete	%dl
               	movzbq	%dl, %rdx
               	testl	%edx, %edx
               	sete	%dl
               	movzbq	%dl, %rdx
               	shll	$0x2, %edx
               	orl	%edx, %ecx
               	movl	%eax, %edx
               	andl	$0x10, %edx
               	testl	%edx, %edx
               	sete	%dl
               	movzbq	%dl, %rdx
               	testl	%edx, %edx
               	sete	%dl
               	movzbq	%dl, %rdx
               	shll	$0x3, %edx
               	orl	%edx, %ecx
               	andl	$0x20, %eax
               	testl	%eax, %eax
               	sete	%al
               	movzbq	%al, %rax
               	testl	%eax, %eax
               	sete	%al
               	movzbq	%al, %rax
               	shll	$0x4, %eax
               	orl	%eax, %ecx
               	movl	%ecx, -0x128(%rbp)
               	movq	<rip>, %rcx # <addr>
               	movabsq	$0x100000001b3, %rsi    # imm = 0x100000001B3
               	xorl	%eax, %eax
               	movzbq	-0x128(%rbp,%rax), %rdi
               	xorq	%rdi, %rcx
               	imulq	%rsi, %rcx
               	incq	%rax
               	cmpl	$0x4, %eax
               	jl	<addr>
               	movq	%rcx, <rip> # <addr>
               	movl	$0x3d, %edi
               	vzeroupper
               	callq	<addr>
               	vmovups	-0x150(%rbp), %ymm14
               	vmovups	-0x190(%rbp), %ymm15
               	vcmpltps	%ymm15, %ymm14, %ymm0
               	vmovups	%ymm0, (%rsp)
               	movq	<rip>, %rcx # <addr>
               	movabsq	$0x100000001b3, %rsi    # imm = 0x100000001B3
               	xorl	%eax, %eax
               	movzbq	(%rsp,%rax), %rdi
               	xorq	%rdi, %rcx
               	imulq	%rsi, %rcx
               	incq	%rax
               	cmpl	$0x20, %eax
               	jl	<addr>
               	movq	%rcx, <rip> # <addr>
               	vmovups	-0x170(%rbp), %ymm14
               	vmovups	-0x1b0(%rbp), %ymm15
               	vcmpltpd	%ymm15, %ymm14, %ymm0
               	vmovups	%ymm0, (%rsp)
               	movq	<rip>, %rcx # <addr>
               	movabsq	$0x100000001b3, %rsi    # imm = 0x100000001B3
               	xorl	%eax, %eax
               	movzbq	(%rsp,%rax), %rdi
               	xorq	%rdi, %rcx
               	imulq	%rsi, %rcx
               	incq	%rax
               	cmpl	$0x20, %eax
               	jl	<addr>
               	movq	%rcx, <rip> # <addr>
               	vmovdqu	-0x150(%rbp), %xmm0
               	vmovdqu	-0x190(%rbp), %xmm1
               	vcmpltss	%xmm1, %xmm0, %xmm0
               	vmovups	%xmm0, (%rsp)
               	movq	<rip>, %rcx # <addr>
               	movabsq	$0x100000001b3, %rsi    # imm = 0x100000001B3
               	xorl	%eax, %eax
               	movzbq	(%rsp,%rax), %rdi
               	xorq	%rdi, %rcx
               	imulq	%rsi, %rcx
               	incq	%rax
               	cmpl	$0x10, %eax
               	jl	<addr>
               	movq	%rcx, <rip> # <addr>
               	vmovdqu	-0x170(%rbp), %xmm0
               	vmovdqu	-0x1b0(%rbp), %xmm1
               	vcmpltsd	%xmm1, %xmm0, %xmm0
               	vmovups	%xmm0, (%rsp)
               	movq	<rip>, %rcx # <addr>
               	movabsq	$0x100000001b3, %rsi    # imm = 0x100000001B3
               	xorl	%eax, %eax
               	movzbq	(%rsp,%rax), %rdi
               	xorq	%rdi, %rcx
               	imulq	%rsi, %rcx
               	incq	%rax
               	cmpl	$0x10, %eax
               	jl	<addr>
               	movq	%rcx, <rip> # <addr>
               	movl	$0x3d, %edi
               	vzeroupper
               	callq	<addr>
               	movl	%eax, %ecx
               	andl	$0x1, %ecx
               	testl	%ecx, %ecx
               	sete	%cl
               	movzbq	%cl, %rcx
               	testl	%ecx, %ecx
               	sete	%cl
               	movzbq	%cl, %rcx
               	movl	%eax, %edx
               	andl	$0x4, %edx
               	testl	%edx, %edx
               	sete	%dl
               	movzbq	%dl, %rdx
               	testl	%edx, %edx
               	sete	%dl
               	movzbq	%dl, %rdx
               	shll	%edx
               	orl	%edx, %ecx
               	movl	%eax, %edx
               	andl	$0x8, %edx
               	testl	%edx, %edx
               	sete	%dl
               	movzbq	%dl, %rdx
               	testl	%edx, %edx
               	sete	%dl
               	movzbq	%dl, %rdx
               	shll	$0x2, %edx
               	orl	%edx, %ecx
               	movl	%eax, %edx
               	andl	$0x10, %edx
               	testl	%edx, %edx
               	sete	%dl
               	movzbq	%dl, %rdx
               	testl	%edx, %edx
               	sete	%dl
               	movzbq	%dl, %rdx
               	shll	$0x3, %edx
               	orl	%edx, %ecx
               	andl	$0x20, %eax
               	testl	%eax, %eax
               	sete	%al
               	movzbq	%al, %rax
               	testl	%eax, %eax
               	sete	%al
               	movzbq	%al, %rax
               	shll	$0x4, %eax
               	orl	%eax, %ecx
               	movl	%ecx, -0x128(%rbp)
               	movq	<rip>, %rcx # <addr>
               	movabsq	$0x100000001b3, %rsi    # imm = 0x100000001B3
               	xorl	%eax, %eax
               	movzbq	-0x128(%rbp,%rax), %rdi
               	xorq	%rdi, %rcx
               	imulq	%rsi, %rcx
               	incq	%rax
               	cmpl	$0x4, %eax
               	jl	<addr>
               	movq	%rcx, <rip> # <addr>
               	movl	$0x3d, %edi
               	vzeroupper
               	callq	<addr>
               	vmovups	-0x150(%rbp), %ymm14
               	vmovups	-0x190(%rbp), %ymm15
               	vcmpleps	%ymm15, %ymm14, %ymm0
               	vmovups	%ymm0, (%rsp)
               	movq	<rip>, %rcx # <addr>
               	movabsq	$0x100000001b3, %rsi    # imm = 0x100000001B3
               	xorl	%eax, %eax
               	movzbq	(%rsp,%rax), %rdi
               	xorq	%rdi, %rcx
               	imulq	%rsi, %rcx
               	incq	%rax
               	cmpl	$0x20, %eax
               	jl	<addr>
               	movq	%rcx, <rip> # <addr>
               	vmovups	-0x170(%rbp), %ymm14
               	vmovups	-0x1b0(%rbp), %ymm15
               	vcmplepd	%ymm15, %ymm14, %ymm0
               	vmovups	%ymm0, (%rsp)
               	movq	<rip>, %rcx # <addr>
               	movabsq	$0x100000001b3, %rsi    # imm = 0x100000001B3
               	xorl	%eax, %eax
               	movzbq	(%rsp,%rax), %rdi
               	xorq	%rdi, %rcx
               	imulq	%rsi, %rcx
               	incq	%rax
               	cmpl	$0x20, %eax
               	jl	<addr>
               	movq	%rcx, <rip> # <addr>
               	vmovdqu	-0x150(%rbp), %xmm0
               	vmovdqu	-0x190(%rbp), %xmm1
               	vcmpless	%xmm1, %xmm0, %xmm0
               	vmovups	%xmm0, (%rsp)
               	movq	<rip>, %rcx # <addr>
               	movabsq	$0x100000001b3, %rsi    # imm = 0x100000001B3
               	xorl	%eax, %eax
               	movzbq	(%rsp,%rax), %rdi
               	xorq	%rdi, %rcx
               	imulq	%rsi, %rcx
               	incq	%rax
               	cmpl	$0x10, %eax
               	jl	<addr>
               	movq	%rcx, <rip> # <addr>
               	vmovdqu	-0x170(%rbp), %xmm0
               	vmovdqu	-0x1b0(%rbp), %xmm1
               	vcmplesd	%xmm1, %xmm0, %xmm0
               	vmovups	%xmm0, (%rsp)
               	movq	<rip>, %rcx # <addr>
               	movabsq	$0x100000001b3, %rsi    # imm = 0x100000001B3
               	xorl	%eax, %eax
               	movzbq	(%rsp,%rax), %rdi
               	xorq	%rdi, %rcx
               	imulq	%rsi, %rcx
               	incq	%rax
               	cmpl	$0x10, %eax
               	jl	<addr>
               	movq	%rcx, <rip> # <addr>
               	movl	$0x3d, %edi
               	vzeroupper
               	callq	<addr>
               	movl	%eax, %ecx
               	andl	$0x1, %ecx
               	testl	%ecx, %ecx
               	sete	%cl
               	movzbq	%cl, %rcx
               	testl	%ecx, %ecx
               	sete	%cl
               	movzbq	%cl, %rcx
               	movl	%eax, %edx
               	andl	$0x4, %edx
               	testl	%edx, %edx
               	sete	%dl
               	movzbq	%dl, %rdx
               	testl	%edx, %edx
               	sete	%dl
               	movzbq	%dl, %rdx
               	shll	%edx
               	orl	%edx, %ecx
               	movl	%eax, %edx
               	andl	$0x8, %edx
               	testl	%edx, %edx
               	sete	%dl
               	movzbq	%dl, %rdx
               	testl	%edx, %edx
               	sete	%dl
               	movzbq	%dl, %rdx
               	shll	$0x2, %edx
               	orl	%edx, %ecx
               	movl	%eax, %edx
               	andl	$0x10, %edx
               	testl	%edx, %edx
               	sete	%dl
               	movzbq	%dl, %rdx
               	testl	%edx, %edx
               	sete	%dl
               	movzbq	%dl, %rdx
               	shll	$0x3, %edx
               	orl	%edx, %ecx
               	andl	$0x20, %eax
               	testl	%eax, %eax
               	sete	%al
               	movzbq	%al, %rax
               	testl	%eax, %eax
               	sete	%al
               	movzbq	%al, %rax
               	shll	$0x4, %eax
               	orl	%eax, %ecx
               	movl	%ecx, -0x128(%rbp)
               	movq	<rip>, %rcx # <addr>
               	movabsq	$0x100000001b3, %rsi    # imm = 0x100000001B3
               	xorl	%eax, %eax
               	movzbq	-0x128(%rbp,%rax), %rdi
               	xorq	%rdi, %rcx
               	imulq	%rsi, %rcx
               	incq	%rax
               	cmpl	$0x4, %eax
               	jl	<addr>
               	movq	%rcx, <rip> # <addr>
               	movl	$0x3d, %edi
               	vzeroupper
               	callq	<addr>
               	vmovups	-0x150(%rbp), %ymm14
               	vmovups	-0x190(%rbp), %ymm15
               	vcmpunordps	%ymm15, %ymm14, %ymm0
               	vmovups	%ymm0, (%rsp)
               	movq	<rip>, %rcx # <addr>
               	movabsq	$0x100000001b3, %rsi    # imm = 0x100000001B3
               	xorl	%eax, %eax
               	movzbq	(%rsp,%rax), %rdi
               	xorq	%rdi, %rcx
               	imulq	%rsi, %rcx
               	incq	%rax
               	cmpl	$0x20, %eax
               	jl	<addr>
               	movq	%rcx, <rip> # <addr>
               	vmovups	-0x170(%rbp), %ymm14
               	vmovups	-0x1b0(%rbp), %ymm15
               	vcmpunordpd	%ymm15, %ymm14, %ymm0
               	vmovups	%ymm0, (%rsp)
               	movq	<rip>, %rcx # <addr>
               	movabsq	$0x100000001b3, %rsi    # imm = 0x100000001B3
               	xorl	%eax, %eax
               	movzbq	(%rsp,%rax), %rdi
               	xorq	%rdi, %rcx
               	imulq	%rsi, %rcx
               	incq	%rax
               	cmpl	$0x20, %eax
               	jl	<addr>
               	movq	%rcx, <rip> # <addr>
               	vmovdqu	-0x150(%rbp), %xmm0
               	vmovdqu	-0x190(%rbp), %xmm1
               	vcmpunordss	%xmm1, %xmm0, %xmm0
               	vmovups	%xmm0, (%rsp)
               	movq	<rip>, %rcx # <addr>
               	movabsq	$0x100000001b3, %rsi    # imm = 0x100000001B3
               	xorl	%eax, %eax
               	movzbq	(%rsp,%rax), %rdi
               	xorq	%rdi, %rcx
               	imulq	%rsi, %rcx
               	incq	%rax
               	cmpl	$0x10, %eax
               	jl	<addr>
               	movq	%rcx, <rip> # <addr>
               	vmovdqu	-0x170(%rbp), %xmm0
               	vmovdqu	-0x1b0(%rbp), %xmm1
               	vcmpunordsd	%xmm1, %xmm0, %xmm0
               	vmovups	%xmm0, (%rsp)
               	movq	<rip>, %rcx # <addr>
               	movabsq	$0x100000001b3, %rsi    # imm = 0x100000001B3
               	xorl	%eax, %eax
               	movzbq	(%rsp,%rax), %rdi
               	xorq	%rdi, %rcx
               	imulq	%rsi, %rcx
               	incq	%rax
               	cmpl	$0x10, %eax
               	jl	<addr>
               	movq	%rcx, <rip> # <addr>
               	movl	$0x3d, %edi
               	vzeroupper
               	callq	<addr>
               	movl	%eax, %ecx
               	andl	$0x1, %ecx
               	testl	%ecx, %ecx
               	sete	%cl
               	movzbq	%cl, %rcx
               	testl	%ecx, %ecx
               	sete	%cl
               	movzbq	%cl, %rcx
               	movl	%eax, %edx
               	andl	$0x4, %edx
               	testl	%edx, %edx
               	sete	%dl
               	movzbq	%dl, %rdx
               	testl	%edx, %edx
               	sete	%dl
               	movzbq	%dl, %rdx
               	shll	%edx
               	orl	%edx, %ecx
               	movl	%eax, %edx
               	andl	$0x8, %edx
               	testl	%edx, %edx
               	sete	%dl
               	movzbq	%dl, %rdx
               	testl	%edx, %edx
               	sete	%dl
               	movzbq	%dl, %rdx
               	shll	$0x2, %edx
               	orl	%edx, %ecx
               	movl	%eax, %edx
               	andl	$0x10, %edx
               	testl	%edx, %edx
               	sete	%dl
               	movzbq	%dl, %rdx
               	testl	%edx, %edx
               	sete	%dl
               	movzbq	%dl, %rdx
               	shll	$0x3, %edx
               	orl	%edx, %ecx
               	andl	$0x20, %eax
               	testl	%eax, %eax
               	sete	%al
               	movzbq	%al, %rax
               	testl	%eax, %eax
               	sete	%al
               	movzbq	%al, %rax
               	shll	$0x4, %eax
               	orl	%eax, %ecx
               	movl	%ecx, -0x128(%rbp)
               	movq	<rip>, %rcx # <addr>
               	movabsq	$0x100000001b3, %rsi    # imm = 0x100000001B3
               	xorl	%eax, %eax
               	movzbq	-0x128(%rbp,%rax), %rdi
               	xorq	%rdi, %rcx
               	imulq	%rsi, %rcx
               	incq	%rax
               	cmpl	$0x4, %eax
               	jl	<addr>
               	movq	%rcx, <rip> # <addr>
               	movl	$0x3d, %edi
               	vzeroupper
               	callq	<addr>
               	vmovups	-0x150(%rbp), %ymm14
               	vmovups	-0x190(%rbp), %ymm15
               	vcmpneqps	%ymm15, %ymm14, %ymm0
               	vmovups	%ymm0, (%rsp)
               	movq	<rip>, %rcx # <addr>
               	movabsq	$0x100000001b3, %rsi    # imm = 0x100000001B3
               	xorl	%eax, %eax
               	movzbq	(%rsp,%rax), %rdi
               	xorq	%rdi, %rcx
               	imulq	%rsi, %rcx
               	incq	%rax
               	cmpl	$0x20, %eax
               	jl	<addr>
               	movq	%rcx, <rip> # <addr>
               	vmovups	-0x170(%rbp), %ymm14
               	vmovups	-0x1b0(%rbp), %ymm15
               	vcmpneqpd	%ymm15, %ymm14, %ymm0
               	vmovups	%ymm0, (%rsp)
               	movq	<rip>, %rcx # <addr>
               	movabsq	$0x100000001b3, %rsi    # imm = 0x100000001B3
               	xorl	%eax, %eax
               	movzbq	(%rsp,%rax), %rdi
               	xorq	%rdi, %rcx
               	imulq	%rsi, %rcx
               	incq	%rax
               	cmpl	$0x20, %eax
               	jl	<addr>
               	movq	%rcx, <rip> # <addr>
               	vmovdqu	-0x150(%rbp), %xmm0
               	vmovdqu	-0x190(%rbp), %xmm1
               	vcmpneqss	%xmm1, %xmm0, %xmm0
               	vmovups	%xmm0, (%rsp)
               	movq	<rip>, %rcx # <addr>
               	movabsq	$0x100000001b3, %rsi    # imm = 0x100000001B3
               	xorl	%eax, %eax
               	movzbq	(%rsp,%rax), %rdi
               	xorq	%rdi, %rcx
               	imulq	%rsi, %rcx
               	incq	%rax
               	cmpl	$0x10, %eax
               	jl	<addr>
               	movq	%rcx, <rip> # <addr>
               	vmovdqu	-0x170(%rbp), %xmm0
               	vmovdqu	-0x1b0(%rbp), %xmm1
               	vcmpneqsd	%xmm1, %xmm0, %xmm0
               	vmovups	%xmm0, (%rsp)
               	movq	<rip>, %rcx # <addr>
               	movabsq	$0x100000001b3, %rsi    # imm = 0x100000001B3
               	xorl	%eax, %eax
               	movzbq	(%rsp,%rax), %rdi
               	xorq	%rdi, %rcx
               	imulq	%rsi, %rcx
               	incq	%rax
               	cmpl	$0x10, %eax
               	jl	<addr>
               	movq	%rcx, <rip> # <addr>
               	movl	$0x3d, %edi
               	vzeroupper
               	callq	<addr>
               	movl	%eax, %ecx
               	andl	$0x1, %ecx
               	testl	%ecx, %ecx
               	sete	%cl
               	movzbq	%cl, %rcx
               	testl	%ecx, %ecx
               	sete	%cl
               	movzbq	%cl, %rcx
               	movl	%eax, %edx
               	andl	$0x4, %edx
               	testl	%edx, %edx
               	sete	%dl
               	movzbq	%dl, %rdx
               	testl	%edx, %edx
               	sete	%dl
               	movzbq	%dl, %rdx
               	shll	%edx
               	orl	%edx, %ecx
               	movl	%eax, %edx
               	andl	$0x8, %edx
               	testl	%edx, %edx
               	sete	%dl
               	movzbq	%dl, %rdx
               	testl	%edx, %edx
               	sete	%dl
               	movzbq	%dl, %rdx
               	shll	$0x2, %edx
               	orl	%edx, %ecx
               	movl	%eax, %edx
               	andl	$0x10, %edx
               	testl	%edx, %edx
               	sete	%dl
               	movzbq	%dl, %rdx
               	testl	%edx, %edx
               	sete	%dl
               	movzbq	%dl, %rdx
               	shll	$0x3, %edx
               	orl	%edx, %ecx
               	andl	$0x20, %eax
               	testl	%eax, %eax
               	sete	%al
               	movzbq	%al, %rax
               	testl	%eax, %eax
               	sete	%al
               	movzbq	%al, %rax
               	shll	$0x4, %eax
               	orl	%eax, %ecx
               	movl	%ecx, -0x128(%rbp)
               	movq	<rip>, %rcx # <addr>
               	movabsq	$0x100000001b3, %rsi    # imm = 0x100000001B3
               	xorl	%eax, %eax
               	movzbq	-0x128(%rbp,%rax), %rdi
               	xorq	%rdi, %rcx
               	imulq	%rsi, %rcx
               	incq	%rax
               	cmpl	$0x4, %eax
               	jl	<addr>
               	movq	%rcx, <rip> # <addr>
               	movl	$0x3d, %edi
               	vzeroupper
               	callq	<addr>
               	vmovups	-0x150(%rbp), %ymm14
               	vmovups	-0x190(%rbp), %ymm15
               	vcmpnltps	%ymm15, %ymm14, %ymm0
               	vmovups	%ymm0, (%rsp)
               	movq	<rip>, %rcx # <addr>
               	movabsq	$0x100000001b3, %rsi    # imm = 0x100000001B3
               	xorl	%eax, %eax
               	movzbq	(%rsp,%rax), %rdi
               	xorq	%rdi, %rcx
               	imulq	%rsi, %rcx
               	incq	%rax
               	cmpl	$0x20, %eax
               	jl	<addr>
               	movq	%rcx, <rip> # <addr>
               	vmovups	-0x170(%rbp), %ymm14
               	vmovups	-0x1b0(%rbp), %ymm15
               	vcmpnltpd	%ymm15, %ymm14, %ymm0
               	vmovups	%ymm0, (%rsp)
               	movq	<rip>, %rcx # <addr>
               	movabsq	$0x100000001b3, %rsi    # imm = 0x100000001B3
               	xorl	%eax, %eax
               	movzbq	(%rsp,%rax), %rdi
               	xorq	%rdi, %rcx
               	imulq	%rsi, %rcx
               	incq	%rax
               	cmpl	$0x20, %eax
               	jl	<addr>
               	movq	%rcx, <rip> # <addr>
               	vmovdqu	-0x150(%rbp), %xmm0
               	vmovdqu	-0x190(%rbp), %xmm1
               	vcmpnltss	%xmm1, %xmm0, %xmm0
               	vmovups	%xmm0, (%rsp)
               	movq	<rip>, %rcx # <addr>
               	movabsq	$0x100000001b3, %rsi    # imm = 0x100000001B3
               	xorl	%eax, %eax
               	movzbq	(%rsp,%rax), %rdi
               	xorq	%rdi, %rcx
               	imulq	%rsi, %rcx
               	incq	%rax
               	cmpl	$0x10, %eax
               	jl	<addr>
               	movq	%rcx, <rip> # <addr>
               	vmovdqu	-0x170(%rbp), %xmm0
               	vmovdqu	-0x1b0(%rbp), %xmm1
               	vcmpnltsd	%xmm1, %xmm0, %xmm0
               	vmovups	%xmm0, (%rsp)
               	movq	<rip>, %rcx # <addr>
               	movabsq	$0x100000001b3, %rsi    # imm = 0x100000001B3
               	xorl	%eax, %eax
               	movzbq	(%rsp,%rax), %rdi
               	xorq	%rdi, %rcx
               	imulq	%rsi, %rcx
               	incq	%rax
               	cmpl	$0x10, %eax
               	jl	<addr>
               	movq	%rcx, <rip> # <addr>
               	movl	$0x3d, %edi
               	vzeroupper
               	callq	<addr>
               	movl	%eax, %ecx
               	andl	$0x1, %ecx
               	testl	%ecx, %ecx
               	sete	%cl
               	movzbq	%cl, %rcx
               	testl	%ecx, %ecx
               	sete	%cl
               	movzbq	%cl, %rcx
               	movl	%eax, %edx
               	andl	$0x4, %edx
               	testl	%edx, %edx
               	sete	%dl
               	movzbq	%dl, %rdx
               	testl	%edx, %edx
               	sete	%dl
               	movzbq	%dl, %rdx
               	shll	%edx
               	orl	%edx, %ecx
               	movl	%eax, %edx
               	andl	$0x8, %edx
               	testl	%edx, %edx
               	sete	%dl
               	movzbq	%dl, %rdx
               	testl	%edx, %edx
               	sete	%dl
               	movzbq	%dl, %rdx
               	shll	$0x2, %edx
               	orl	%edx, %ecx
               	movl	%eax, %edx
               	andl	$0x10, %edx
               	testl	%edx, %edx
               	sete	%dl
               	movzbq	%dl, %rdx
               	testl	%edx, %edx
               	sete	%dl
               	movzbq	%dl, %rdx
               	shll	$0x3, %edx
               	orl	%edx, %ecx
               	andl	$0x20, %eax
               	testl	%eax, %eax
               	sete	%al
               	movzbq	%al, %rax
               	testl	%eax, %eax
               	sete	%al
               	movzbq	%al, %rax
               	shll	$0x4, %eax
               	orl	%eax, %ecx
               	movl	%ecx, -0x128(%rbp)
               	movq	<rip>, %rcx # <addr>
               	movabsq	$0x100000001b3, %rsi    # imm = 0x100000001B3
               	xorl	%eax, %eax
               	movzbq	-0x128(%rbp,%rax), %rdi
               	xorq	%rdi, %rcx
               	imulq	%rsi, %rcx
               	incq	%rax
               	cmpl	$0x4, %eax
               	jl	<addr>
               	movq	%rcx, <rip> # <addr>
               	movl	$0x3d, %edi
               	vzeroupper
               	callq	<addr>
               	vmovups	-0x150(%rbp), %ymm14
               	vmovups	-0x190(%rbp), %ymm15
               	vcmpnleps	%ymm15, %ymm14, %ymm0
               	vmovups	%ymm0, (%rsp)
               	movq	<rip>, %rcx # <addr>
               	movabsq	$0x100000001b3, %rsi    # imm = 0x100000001B3
               	xorl	%eax, %eax
               	movzbq	(%rsp,%rax), %rdi
               	xorq	%rdi, %rcx
               	imulq	%rsi, %rcx
               	incq	%rax
               	cmpl	$0x20, %eax
               	jl	<addr>
               	movq	%rcx, <rip> # <addr>
               	vmovups	-0x170(%rbp), %ymm14
               	vmovups	-0x1b0(%rbp), %ymm15
               	vcmpnlepd	%ymm15, %ymm14, %ymm0
               	vmovups	%ymm0, (%rsp)
               	movq	<rip>, %rcx # <addr>
               	movabsq	$0x100000001b3, %rsi    # imm = 0x100000001B3
               	xorl	%eax, %eax
               	movzbq	(%rsp,%rax), %rdi
               	xorq	%rdi, %rcx
               	imulq	%rsi, %rcx
               	incq	%rax
               	cmpl	$0x20, %eax
               	jl	<addr>
               	movq	%rcx, <rip> # <addr>
               	vmovdqu	-0x150(%rbp), %xmm0
               	vmovdqu	-0x190(%rbp), %xmm1
               	vcmpnless	%xmm1, %xmm0, %xmm0
               	vmovups	%xmm0, (%rsp)
               	movq	<rip>, %rcx # <addr>
               	movabsq	$0x100000001b3, %rsi    # imm = 0x100000001B3
               	xorl	%eax, %eax
               	movzbq	(%rsp,%rax), %rdi
               	xorq	%rdi, %rcx
               	imulq	%rsi, %rcx
               	incq	%rax
               	cmpl	$0x10, %eax
               	jl	<addr>
               	movq	%rcx, <rip> # <addr>
               	vmovdqu	-0x170(%rbp), %xmm0
               	vmovdqu	-0x1b0(%rbp), %xmm1
               	vcmpnlesd	%xmm1, %xmm0, %xmm0
               	vmovups	%xmm0, (%rsp)
               	movq	<rip>, %rcx # <addr>
               	movabsq	$0x100000001b3, %rsi    # imm = 0x100000001B3
               	xorl	%eax, %eax
               	movzbq	(%rsp,%rax), %rdi
               	xorq	%rdi, %rcx
               	imulq	%rsi, %rcx
               	incq	%rax
               	cmpl	$0x10, %eax
               	jl	<addr>
               	movq	%rcx, <rip> # <addr>
               	movl	$0x3d, %edi
               	vzeroupper
               	callq	<addr>
               	movl	%eax, %ecx
               	andl	$0x1, %ecx
               	testl	%ecx, %ecx
               	sete	%cl
               	movzbq	%cl, %rcx
               	testl	%ecx, %ecx
               	sete	%cl
               	movzbq	%cl, %rcx
               	movl	%eax, %edx
               	andl	$0x4, %edx
               	testl	%edx, %edx
               	sete	%dl
               	movzbq	%dl, %rdx
               	testl	%edx, %edx
               	sete	%dl
               	movzbq	%dl, %rdx
               	shll	%edx
               	orl	%edx, %ecx
               	movl	%eax, %edx
               	andl	$0x8, %edx
               	testl	%edx, %edx
               	sete	%dl
               	movzbq	%dl, %rdx
               	testl	%edx, %edx
               	sete	%dl
               	movzbq	%dl, %rdx
               	shll	$0x2, %edx
               	orl	%edx, %ecx
               	movl	%eax, %edx
               	andl	$0x10, %edx
               	testl	%edx, %edx
               	sete	%dl
               	movzbq	%dl, %rdx
               	testl	%edx, %edx
               	sete	%dl
               	movzbq	%dl, %rdx
               	shll	$0x3, %edx
               	orl	%edx, %ecx
               	andl	$0x20, %eax
               	testl	%eax, %eax
               	sete	%al
               	movzbq	%al, %rax
               	testl	%eax, %eax
               	sete	%al
               	movzbq	%al, %rax
               	shll	$0x4, %eax
               	orl	%eax, %ecx
               	movl	%ecx, -0x128(%rbp)
               	movq	<rip>, %rcx # <addr>
               	movabsq	$0x100000001b3, %rsi    # imm = 0x100000001B3
               	xorl	%eax, %eax
               	movzbq	-0x128(%rbp,%rax), %rdi
               	xorq	%rdi, %rcx
               	imulq	%rsi, %rcx
               	incq	%rax
               	cmpl	$0x4, %eax
               	jl	<addr>
               	movq	%rcx, <rip> # <addr>
               	movl	$0x3d, %edi
               	vzeroupper
               	callq	<addr>
               	vmovups	-0x150(%rbp), %ymm14
               	vmovups	-0x190(%rbp), %ymm15
               	vcmpordps	%ymm15, %ymm14, %ymm0
               	vmovups	%ymm0, (%rsp)
               	movq	<rip>, %rcx # <addr>
               	movabsq	$0x100000001b3, %rsi    # imm = 0x100000001B3
               	xorl	%eax, %eax
               	movzbq	(%rsp,%rax), %rdi
               	xorq	%rdi, %rcx
               	imulq	%rsi, %rcx
               	incq	%rax
               	cmpl	$0x20, %eax
               	jl	<addr>
               	movq	%rcx, <rip> # <addr>
               	vmovups	-0x170(%rbp), %ymm14
               	vmovups	-0x1b0(%rbp), %ymm15
               	vcmpordpd	%ymm15, %ymm14, %ymm0
               	vmovups	%ymm0, (%rsp)
               	movq	<rip>, %rcx # <addr>
               	movabsq	$0x100000001b3, %rsi    # imm = 0x100000001B3
               	xorl	%eax, %eax
               	movzbq	(%rsp,%rax), %rdi
               	xorq	%rdi, %rcx
               	imulq	%rsi, %rcx
               	incq	%rax
               	cmpl	$0x20, %eax
               	jl	<addr>
               	movq	%rcx, <rip> # <addr>
               	vmovdqu	-0x150(%rbp), %xmm0
               	vmovdqu	-0x190(%rbp), %xmm1
               	vcmpordss	%xmm1, %xmm0, %xmm0
               	vmovups	%xmm0, (%rsp)
               	movq	<rip>, %rcx # <addr>
               	movabsq	$0x100000001b3, %rsi    # imm = 0x100000001B3
               	xorl	%eax, %eax
               	movzbq	(%rsp,%rax), %rdi
               	xorq	%rdi, %rcx
               	imulq	%rsi, %rcx
               	incq	%rax
               	cmpl	$0x10, %eax
               	jl	<addr>
               	movq	%rcx, <rip> # <addr>
               	vmovdqu	-0x170(%rbp), %xmm0
               	vmovdqu	-0x1b0(%rbp), %xmm1
               	vcmpordsd	%xmm1, %xmm0, %xmm0
               	vmovups	%xmm0, (%rsp)
               	movq	<rip>, %rcx # <addr>
               	movabsq	$0x100000001b3, %rsi    # imm = 0x100000001B3
               	xorl	%eax, %eax
               	movzbq	(%rsp,%rax), %rdi
               	xorq	%rdi, %rcx
               	imulq	%rsi, %rcx
               	incq	%rax
               	cmpl	$0x10, %eax
               	jl	<addr>
               	movq	%rcx, <rip> # <addr>
               	movl	$0x3d, %edi
               	vzeroupper
               	callq	<addr>
               	movl	%eax, %ecx
               	andl	$0x1, %ecx
               	testl	%ecx, %ecx
               	sete	%cl
               	movzbq	%cl, %rcx
               	testl	%ecx, %ecx
               	sete	%cl
               	movzbq	%cl, %rcx
               	movl	%eax, %edx
               	andl	$0x4, %edx
               	testl	%edx, %edx
               	sete	%dl
               	movzbq	%dl, %rdx
               	testl	%edx, %edx
               	sete	%dl
               	movzbq	%dl, %rdx
               	shll	%edx
               	orl	%edx, %ecx
               	movl	%eax, %edx
               	andl	$0x8, %edx
               	testl	%edx, %edx
               	sete	%dl
               	movzbq	%dl, %rdx
               	testl	%edx, %edx
               	sete	%dl
               	movzbq	%dl, %rdx
               	shll	$0x2, %edx
               	orl	%edx, %ecx
               	movl	%eax, %edx
               	andl	$0x10, %edx
               	testl	%edx, %edx
               	sete	%dl
               	movzbq	%dl, %rdx
               	testl	%edx, %edx
               	sete	%dl
               	movzbq	%dl, %rdx
               	shll	$0x3, %edx
               	orl	%edx, %ecx
               	andl	$0x20, %eax
               	testl	%eax, %eax
               	sete	%al
               	movzbq	%al, %rax
               	testl	%eax, %eax
               	sete	%al
               	movzbq	%al, %rax
               	shll	$0x4, %eax
               	orl	%eax, %ecx
               	movl	%ecx, -0x128(%rbp)
               	movq	<rip>, %rcx # <addr>
               	movabsq	$0x100000001b3, %rsi    # imm = 0x100000001B3
               	xorl	%eax, %eax
               	movzbq	-0x128(%rbp,%rax), %rdi
               	xorq	%rdi, %rcx
               	imulq	%rsi, %rcx
               	incq	%rax
               	cmpl	$0x4, %eax
               	jl	<addr>
               	movq	%rcx, <rip> # <addr>
               	movl	$0x3d, %edi
               	vzeroupper
               	callq	<addr>
               	vmovups	-0x150(%rbp), %ymm14
               	vmovups	-0x190(%rbp), %ymm15
               	vcmpeq_uqps	%ymm15, %ymm14, %ymm0
               	vmovups	%ymm0, (%rsp)
               	movq	<rip>, %rcx # <addr>
               	movabsq	$0x100000001b3, %rsi    # imm = 0x100000001B3
               	xorl	%eax, %eax
               	movzbq	(%rsp,%rax), %rdi
               	xorq	%rdi, %rcx
               	imulq	%rsi, %rcx
               	incq	%rax
               	cmpl	$0x20, %eax
               	jl	<addr>
               	movq	%rcx, <rip> # <addr>
               	vmovups	-0x170(%rbp), %ymm14
               	vmovups	-0x1b0(%rbp), %ymm15
               	vcmpeq_uqpd	%ymm15, %ymm14, %ymm0
               	vmovups	%ymm0, (%rsp)
               	movq	<rip>, %rcx # <addr>
               	movabsq	$0x100000001b3, %rsi    # imm = 0x100000001B3
               	xorl	%eax, %eax
               	movzbq	(%rsp,%rax), %rdi
               	xorq	%rdi, %rcx
               	imulq	%rsi, %rcx
               	incq	%rax
               	cmpl	$0x20, %eax
               	jl	<addr>
               	movq	%rcx, <rip> # <addr>
               	vmovdqu	-0x150(%rbp), %xmm0
               	vmovdqu	-0x190(%rbp), %xmm1
               	vcmpeq_uqss	%xmm1, %xmm0, %xmm0
               	vmovups	%xmm0, (%rsp)
               	movq	<rip>, %rcx # <addr>
               	movabsq	$0x100000001b3, %rsi    # imm = 0x100000001B3
               	xorl	%eax, %eax
               	movzbq	(%rsp,%rax), %rdi
               	xorq	%rdi, %rcx
               	imulq	%rsi, %rcx
               	incq	%rax
               	cmpl	$0x10, %eax
               	jl	<addr>
               	movq	%rcx, <rip> # <addr>
               	vmovdqu	-0x170(%rbp), %xmm0
               	vmovdqu	-0x1b0(%rbp), %xmm1
               	vcmpeq_uqsd	%xmm1, %xmm0, %xmm0
               	vmovups	%xmm0, (%rsp)
               	movq	<rip>, %rcx # <addr>
               	movabsq	$0x100000001b3, %rsi    # imm = 0x100000001B3
               	xorl	%eax, %eax
               	movzbq	(%rsp,%rax), %rdi
               	xorq	%rdi, %rcx
               	imulq	%rsi, %rcx
               	incq	%rax
               	cmpl	$0x10, %eax
               	jl	<addr>
               	movq	%rcx, <rip> # <addr>
               	movl	$0x3d, %edi
               	vzeroupper
               	callq	<addr>
               	movl	%eax, %ecx
               	andl	$0x1, %ecx
               	testl	%ecx, %ecx
               	sete	%cl
               	movzbq	%cl, %rcx
               	testl	%ecx, %ecx
               	sete	%cl
               	movzbq	%cl, %rcx
               	movl	%eax, %edx
               	andl	$0x4, %edx
               	testl	%edx, %edx
               	sete	%dl
               	movzbq	%dl, %rdx
               	testl	%edx, %edx
               	sete	%dl
               	movzbq	%dl, %rdx
               	shll	%edx
               	orl	%edx, %ecx
               	movl	%eax, %edx
               	andl	$0x8, %edx
               	testl	%edx, %edx
               	sete	%dl
               	movzbq	%dl, %rdx
               	testl	%edx, %edx
               	sete	%dl
               	movzbq	%dl, %rdx
               	shll	$0x2, %edx
               	orl	%edx, %ecx
               	movl	%eax, %edx
               	andl	$0x10, %edx
               	testl	%edx, %edx
               	sete	%dl
               	movzbq	%dl, %rdx
               	testl	%edx, %edx
               	sete	%dl
               	movzbq	%dl, %rdx
               	shll	$0x3, %edx
               	orl	%edx, %ecx
               	andl	$0x20, %eax
               	testl	%eax, %eax
               	sete	%al
               	movzbq	%al, %rax
               	testl	%eax, %eax
               	sete	%al
               	movzbq	%al, %rax
               	shll	$0x4, %eax
               	orl	%eax, %ecx
               	movl	%ecx, -0x128(%rbp)
               	movq	<rip>, %rcx # <addr>
               	movabsq	$0x100000001b3, %rsi    # imm = 0x100000001B3
               	xorl	%eax, %eax
               	movzbq	-0x128(%rbp,%rax), %rdi
               	xorq	%rdi, %rcx
               	imulq	%rsi, %rcx
               	incq	%rax
               	cmpl	$0x4, %eax
               	jl	<addr>
               	movq	%rcx, <rip> # <addr>
               	movl	$0x3d, %edi
               	vzeroupper
               	callq	<addr>
               	vmovups	-0x150(%rbp), %ymm14
               	vmovups	-0x190(%rbp), %ymm15
               	vcmpngeps	%ymm15, %ymm14, %ymm0
               	vmovups	%ymm0, (%rsp)
               	movq	<rip>, %rcx # <addr>
               	movabsq	$0x100000001b3, %rsi    # imm = 0x100000001B3
               	xorl	%eax, %eax
               	movzbq	(%rsp,%rax), %rdi
               	xorq	%rdi, %rcx
               	imulq	%rsi, %rcx
               	incq	%rax
               	cmpl	$0x20, %eax
               	jl	<addr>
               	movq	%rcx, <rip> # <addr>
               	vmovups	-0x170(%rbp), %ymm14
               	vmovups	-0x1b0(%rbp), %ymm15
               	vcmpngepd	%ymm15, %ymm14, %ymm0
               	vmovups	%ymm0, (%rsp)
               	movq	<rip>, %rcx # <addr>
               	movabsq	$0x100000001b3, %rsi    # imm = 0x100000001B3
               	xorl	%eax, %eax
               	movzbq	(%rsp,%rax), %rdi
               	xorq	%rdi, %rcx
               	imulq	%rsi, %rcx
               	incq	%rax
               	cmpl	$0x20, %eax
               	jl	<addr>
               	movq	%rcx, <rip> # <addr>
               	vmovdqu	-0x150(%rbp), %xmm0
               	vmovdqu	-0x190(%rbp), %xmm1
               	vcmpngess	%xmm1, %xmm0, %xmm0
               	vmovups	%xmm0, (%rsp)
               	movq	<rip>, %rcx # <addr>
               	movabsq	$0x100000001b3, %rsi    # imm = 0x100000001B3
               	xorl	%eax, %eax
               	movzbq	(%rsp,%rax), %rdi
               	xorq	%rdi, %rcx
               	imulq	%rsi, %rcx
               	incq	%rax
               	cmpl	$0x10, %eax
               	jl	<addr>
               	movq	%rcx, <rip> # <addr>
               	vmovdqu	-0x170(%rbp), %xmm0
               	vmovdqu	-0x1b0(%rbp), %xmm1
               	vcmpngesd	%xmm1, %xmm0, %xmm0
               	vmovups	%xmm0, (%rsp)
               	movq	<rip>, %rcx # <addr>
               	movabsq	$0x100000001b3, %rsi    # imm = 0x100000001B3
               	xorl	%eax, %eax
               	movzbq	(%rsp,%rax), %rdi
               	xorq	%rdi, %rcx
               	imulq	%rsi, %rcx
               	incq	%rax
               	cmpl	$0x10, %eax
               	jl	<addr>
               	movq	%rcx, <rip> # <addr>
               	movl	$0x3d, %edi
               	vzeroupper
               	callq	<addr>
               	movl	%eax, %ecx
               	andl	$0x1, %ecx
               	testl	%ecx, %ecx
               	sete	%cl
               	movzbq	%cl, %rcx
               	testl	%ecx, %ecx
               	sete	%cl
               	movzbq	%cl, %rcx
               	movl	%eax, %edx
               	andl	$0x4, %edx
               	testl	%edx, %edx
               	sete	%dl
               	movzbq	%dl, %rdx
               	testl	%edx, %edx
               	sete	%dl
               	movzbq	%dl, %rdx
               	shll	%edx
               	orl	%edx, %ecx
               	movl	%eax, %edx
               	andl	$0x8, %edx
               	testl	%edx, %edx
               	sete	%dl
               	movzbq	%dl, %rdx
               	testl	%edx, %edx
               	sete	%dl
               	movzbq	%dl, %rdx
               	shll	$0x2, %edx
               	orl	%edx, %ecx
               	movl	%eax, %edx
               	andl	$0x10, %edx
               	testl	%edx, %edx
               	sete	%dl
               	movzbq	%dl, %rdx
               	testl	%edx, %edx
               	sete	%dl
               	movzbq	%dl, %rdx
               	shll	$0x3, %edx
               	orl	%edx, %ecx
               	andl	$0x20, %eax
               	testl	%eax, %eax
               	sete	%al
               	movzbq	%al, %rax
               	testl	%eax, %eax
               	sete	%al
               	movzbq	%al, %rax
               	shll	$0x4, %eax
               	orl	%eax, %ecx
               	movl	%ecx, -0x128(%rbp)
               	movq	<rip>, %rcx # <addr>
               	movabsq	$0x100000001b3, %rsi    # imm = 0x100000001B3
               	xorl	%eax, %eax
               	movzbq	-0x128(%rbp,%rax), %rdi
               	xorq	%rdi, %rcx
               	imulq	%rsi, %rcx
               	incq	%rax
               	cmpl	$0x4, %eax
               	jl	<addr>
               	movq	%rcx, <rip> # <addr>
               	movl	$0x3d, %edi
               	vzeroupper
               	callq	<addr>
               	vmovups	-0x150(%rbp), %ymm14
               	vmovups	-0x190(%rbp), %ymm15
               	vcmpngtps	%ymm15, %ymm14, %ymm0
               	vmovups	%ymm0, (%rsp)
               	movq	<rip>, %rcx # <addr>
               	movabsq	$0x100000001b3, %rsi    # imm = 0x100000001B3
               	xorl	%eax, %eax
               	movzbq	(%rsp,%rax), %rdi
               	xorq	%rdi, %rcx
               	imulq	%rsi, %rcx
               	incq	%rax
               	cmpl	$0x20, %eax
               	jl	<addr>
               	movq	%rcx, <rip> # <addr>
               	vmovups	-0x170(%rbp), %ymm14
               	vmovups	-0x1b0(%rbp), %ymm15
               	vcmpngtpd	%ymm15, %ymm14, %ymm0
               	vmovups	%ymm0, (%rsp)
               	movq	<rip>, %rcx # <addr>
               	movabsq	$0x100000001b3, %rsi    # imm = 0x100000001B3
               	xorl	%eax, %eax
               	movzbq	(%rsp,%rax), %rdi
               	xorq	%rdi, %rcx
               	imulq	%rsi, %rcx
               	incq	%rax
               	cmpl	$0x20, %eax
               	jl	<addr>
               	movq	%rcx, <rip> # <addr>
               	vmovdqu	-0x150(%rbp), %xmm0
               	vmovdqu	-0x190(%rbp), %xmm1
               	vcmpngtss	%xmm1, %xmm0, %xmm0
               	vmovups	%xmm0, (%rsp)
               	movq	<rip>, %rcx # <addr>
               	movabsq	$0x100000001b3, %rsi    # imm = 0x100000001B3
               	xorl	%eax, %eax
               	movzbq	(%rsp,%rax), %rdi
               	xorq	%rdi, %rcx
               	imulq	%rsi, %rcx
               	incq	%rax
               	cmpl	$0x10, %eax
               	jl	<addr>
               	movq	%rcx, <rip> # <addr>
               	vmovdqu	-0x170(%rbp), %xmm0
               	vmovdqu	-0x1b0(%rbp), %xmm1
               	vcmpngtsd	%xmm1, %xmm0, %xmm0
               	vmovups	%xmm0, (%rsp)
               	movq	<rip>, %rcx # <addr>
               	movabsq	$0x100000001b3, %rsi    # imm = 0x100000001B3
               	xorl	%eax, %eax
               	movzbq	(%rsp,%rax), %rdi
               	xorq	%rdi, %rcx
               	imulq	%rsi, %rcx
               	incq	%rax
               	cmpl	$0x10, %eax
               	jl	<addr>
               	movq	%rcx, <rip> # <addr>
               	movl	$0x3d, %edi
               	vzeroupper
               	callq	<addr>
               	movl	%eax, %ecx
               	andl	$0x1, %ecx
               	testl	%ecx, %ecx
               	sete	%cl
               	movzbq	%cl, %rcx
               	testl	%ecx, %ecx
               	sete	%cl
               	movzbq	%cl, %rcx
               	movl	%eax, %edx
               	andl	$0x4, %edx
               	testl	%edx, %edx
               	sete	%dl
               	movzbq	%dl, %rdx
               	testl	%edx, %edx
               	sete	%dl
               	movzbq	%dl, %rdx
               	shll	%edx
               	orl	%edx, %ecx
               	movl	%eax, %edx
               	andl	$0x8, %edx
               	testl	%edx, %edx
               	sete	%dl
               	movzbq	%dl, %rdx
               	testl	%edx, %edx
               	sete	%dl
               	movzbq	%dl, %rdx
               	shll	$0x2, %edx
               	orl	%edx, %ecx
               	movl	%eax, %edx
               	andl	$0x10, %edx
               	testl	%edx, %edx
               	sete	%dl
               	movzbq	%dl, %rdx
               	testl	%edx, %edx
               	sete	%dl
               	movzbq	%dl, %rdx
               	shll	$0x3, %edx
               	orl	%edx, %ecx
               	andl	$0x20, %eax
               	testl	%eax, %eax
               	sete	%al
               	movzbq	%al, %rax
               	testl	%eax, %eax
               	sete	%al
               	movzbq	%al, %rax
               	shll	$0x4, %eax
               	orl	%eax, %ecx
               	movl	%ecx, -0x128(%rbp)
               	movq	<rip>, %rcx # <addr>
               	movabsq	$0x100000001b3, %rsi    # imm = 0x100000001B3
               	xorl	%eax, %eax
               	movzbq	-0x128(%rbp,%rax), %rdi
               	xorq	%rdi, %rcx
               	imulq	%rsi, %rcx
               	incq	%rax
               	cmpl	$0x4, %eax
               	jl	<addr>
               	movq	%rcx, <rip> # <addr>
               	movl	$0x3d, %edi
               	vzeroupper
               	callq	<addr>
               	vmovups	-0x150(%rbp), %ymm14
               	vmovups	-0x190(%rbp), %ymm15
               	vcmpfalseps	%ymm15, %ymm14, %ymm0
               	vmovups	%ymm0, (%rsp)
               	movq	<rip>, %rcx # <addr>
               	movabsq	$0x100000001b3, %rsi    # imm = 0x100000001B3
               	xorl	%eax, %eax
               	movzbq	(%rsp,%rax), %rdi
               	xorq	%rdi, %rcx
               	imulq	%rsi, %rcx
               	incq	%rax
               	cmpl	$0x20, %eax
               	jl	<addr>
               	movq	%rcx, <rip> # <addr>
               	vmovups	-0x170(%rbp), %ymm14
               	vmovups	-0x1b0(%rbp), %ymm15
               	vcmpfalsepd	%ymm15, %ymm14, %ymm0
               	vmovups	%ymm0, (%rsp)
               	movq	<rip>, %rcx # <addr>
               	movabsq	$0x100000001b3, %rsi    # imm = 0x100000001B3
               	xorl	%eax, %eax
               	movzbq	(%rsp,%rax), %rdi
               	xorq	%rdi, %rcx
               	imulq	%rsi, %rcx
               	incq	%rax
               	cmpl	$0x20, %eax
               	jl	<addr>
               	movq	%rcx, <rip> # <addr>
               	vmovdqu	-0x150(%rbp), %xmm0
               	vmovdqu	-0x190(%rbp), %xmm1
               	vcmpfalsess	%xmm1, %xmm0, %xmm0
               	vmovups	%xmm0, (%rsp)
               	movq	<rip>, %rcx # <addr>
               	movabsq	$0x100000001b3, %rsi    # imm = 0x100000001B3
               	xorl	%eax, %eax
               	movzbq	(%rsp,%rax), %rdi
               	xorq	%rdi, %rcx
               	imulq	%rsi, %rcx
               	incq	%rax
               	cmpl	$0x10, %eax
               	jl	<addr>
               	movq	%rcx, <rip> # <addr>
               	vmovdqu	-0x170(%rbp), %xmm0
               	vmovdqu	-0x1b0(%rbp), %xmm1
               	vcmpfalsesd	%xmm1, %xmm0, %xmm0
               	vmovups	%xmm0, (%rsp)
               	movq	<rip>, %rcx # <addr>
               	movabsq	$0x100000001b3, %rsi    # imm = 0x100000001B3
               	xorl	%eax, %eax
               	movzbq	(%rsp,%rax), %rdi
               	xorq	%rdi, %rcx
               	imulq	%rsi, %rcx
               	incq	%rax
               	cmpl	$0x10, %eax
               	jl	<addr>
               	movq	%rcx, <rip> # <addr>
               	movl	$0x3d, %edi
               	vzeroupper
               	callq	<addr>
               	movl	%eax, %ecx
               	andl	$0x1, %ecx
               	testl	%ecx, %ecx
               	sete	%cl
               	movzbq	%cl, %rcx
               	testl	%ecx, %ecx
               	sete	%cl
               	movzbq	%cl, %rcx
               	movl	%eax, %edx
               	andl	$0x4, %edx
               	testl	%edx, %edx
               	sete	%dl
               	movzbq	%dl, %rdx
               	testl	%edx, %edx
               	sete	%dl
               	movzbq	%dl, %rdx
               	shll	%edx
               	orl	%edx, %ecx
               	movl	%eax, %edx
               	andl	$0x8, %edx
               	testl	%edx, %edx
               	sete	%dl
               	movzbq	%dl, %rdx
               	testl	%edx, %edx
               	sete	%dl
               	movzbq	%dl, %rdx
               	shll	$0x2, %edx
               	orl	%edx, %ecx
               	movl	%eax, %edx
               	andl	$0x10, %edx
               	testl	%edx, %edx
               	sete	%dl
               	movzbq	%dl, %rdx
               	testl	%edx, %edx
               	sete	%dl
               	movzbq	%dl, %rdx
               	shll	$0x3, %edx
               	orl	%edx, %ecx
               	andl	$0x20, %eax
               	testl	%eax, %eax
               	sete	%al
               	movzbq	%al, %rax
               	testl	%eax, %eax
               	sete	%al
               	movzbq	%al, %rax
               	shll	$0x4, %eax
               	orl	%eax, %ecx
               	movl	%ecx, -0x128(%rbp)
               	movq	<rip>, %rcx # <addr>
               	movabsq	$0x100000001b3, %rsi    # imm = 0x100000001B3
               	xorl	%eax, %eax
               	movzbq	-0x128(%rbp,%rax), %rdi
               	xorq	%rdi, %rcx
               	imulq	%rsi, %rcx
               	incq	%rax
               	cmpl	$0x4, %eax
               	jl	<addr>
               	movq	%rcx, <rip> # <addr>
               	movl	$0x3d, %edi
               	vzeroupper
               	callq	<addr>
               	vmovups	-0x150(%rbp), %ymm14
               	vmovups	-0x190(%rbp), %ymm15
               	vcmpneq_oqps	%ymm15, %ymm14, %ymm0
               	vmovups	%ymm0, (%rsp)
               	movq	<rip>, %rcx # <addr>
               	movabsq	$0x100000001b3, %rsi    # imm = 0x100000001B3
               	xorl	%eax, %eax
               	movzbq	(%rsp,%rax), %rdi
               	xorq	%rdi, %rcx
               	imulq	%rsi, %rcx
               	incq	%rax
               	cmpl	$0x20, %eax
               	jl	<addr>
               	movq	%rcx, <rip> # <addr>
               	vmovups	-0x170(%rbp), %ymm14
               	vmovups	-0x1b0(%rbp), %ymm15
               	vcmpneq_oqpd	%ymm15, %ymm14, %ymm0
               	vmovups	%ymm0, (%rsp)
               	movq	<rip>, %rcx # <addr>
               	movabsq	$0x100000001b3, %rsi    # imm = 0x100000001B3
               	xorl	%eax, %eax
               	movzbq	(%rsp,%rax), %rdi
               	xorq	%rdi, %rcx
               	imulq	%rsi, %rcx
               	incq	%rax
               	cmpl	$0x20, %eax
               	jl	<addr>
               	movq	%rcx, <rip> # <addr>
               	vmovdqu	-0x150(%rbp), %xmm0
               	vmovdqu	-0x190(%rbp), %xmm1
               	vcmpneq_oqss	%xmm1, %xmm0, %xmm0
               	vmovups	%xmm0, (%rsp)
               	movq	<rip>, %rcx # <addr>
               	movabsq	$0x100000001b3, %rsi    # imm = 0x100000001B3
               	xorl	%eax, %eax
               	movzbq	(%rsp,%rax), %rdi
               	xorq	%rdi, %rcx
               	imulq	%rsi, %rcx
               	incq	%rax
               	cmpl	$0x10, %eax
               	jl	<addr>
               	movq	%rcx, <rip> # <addr>
               	vmovdqu	-0x170(%rbp), %xmm0
               	vmovdqu	-0x1b0(%rbp), %xmm1
               	vcmpneq_oqsd	%xmm1, %xmm0, %xmm0
               	vmovups	%xmm0, (%rsp)
               	movq	<rip>, %rcx # <addr>
               	movabsq	$0x100000001b3, %rsi    # imm = 0x100000001B3
               	xorl	%eax, %eax
               	movzbq	(%rsp,%rax), %rdi
               	xorq	%rdi, %rcx
               	imulq	%rsi, %rcx
               	incq	%rax
               	cmpl	$0x10, %eax
               	jl	<addr>
               	movq	%rcx, <rip> # <addr>
               	movl	$0x3d, %edi
               	vzeroupper
               	callq	<addr>
               	movl	%eax, %ecx
               	andl	$0x1, %ecx
               	testl	%ecx, %ecx
               	sete	%cl
               	movzbq	%cl, %rcx
               	testl	%ecx, %ecx
               	sete	%cl
               	movzbq	%cl, %rcx
               	movl	%eax, %edx
               	andl	$0x4, %edx
               	testl	%edx, %edx
               	sete	%dl
               	movzbq	%dl, %rdx
               	testl	%edx, %edx
               	sete	%dl
               	movzbq	%dl, %rdx
               	shll	%edx
               	orl	%edx, %ecx
               	movl	%eax, %edx
               	andl	$0x8, %edx
               	testl	%edx, %edx
               	sete	%dl
               	movzbq	%dl, %rdx
               	testl	%edx, %edx
               	sete	%dl
               	movzbq	%dl, %rdx
               	shll	$0x2, %edx
               	orl	%edx, %ecx
               	movl	%eax, %edx
               	andl	$0x10, %edx
               	testl	%edx, %edx
               	sete	%dl
               	movzbq	%dl, %rdx
               	testl	%edx, %edx
               	sete	%dl
               	movzbq	%dl, %rdx
               	shll	$0x3, %edx
               	orl	%edx, %ecx
               	andl	$0x20, %eax
               	testl	%eax, %eax
               	sete	%al
               	movzbq	%al, %rax
               	testl	%eax, %eax
               	sete	%al
               	movzbq	%al, %rax
               	shll	$0x4, %eax
               	orl	%eax, %ecx
               	movl	%ecx, -0x128(%rbp)
               	movq	<rip>, %rcx # <addr>
               	movabsq	$0x100000001b3, %rsi    # imm = 0x100000001B3
               	xorl	%eax, %eax
               	movzbq	-0x128(%rbp,%rax), %rdi
               	xorq	%rdi, %rcx
               	imulq	%rsi, %rcx
               	incq	%rax
               	cmpl	$0x4, %eax
               	jl	<addr>
               	movq	%rcx, <rip> # <addr>
               	movl	$0x3d, %edi
               	vzeroupper
               	callq	<addr>
               	vmovups	-0x150(%rbp), %ymm14
               	vmovups	-0x190(%rbp), %ymm15
               	vcmpgeps	%ymm15, %ymm14, %ymm0
               	vmovups	%ymm0, (%rsp)
               	movq	<rip>, %rcx # <addr>
               	movabsq	$0x100000001b3, %rsi    # imm = 0x100000001B3
               	xorl	%eax, %eax
               	movzbq	(%rsp,%rax), %rdi
               	xorq	%rdi, %rcx
               	imulq	%rsi, %rcx
               	incq	%rax
               	cmpl	$0x20, %eax
               	jl	<addr>
               	movq	%rcx, <rip> # <addr>
               	vmovups	-0x170(%rbp), %ymm14
               	vmovups	-0x1b0(%rbp), %ymm15
               	vcmpgepd	%ymm15, %ymm14, %ymm0
               	vmovups	%ymm0, (%rsp)
               	movq	<rip>, %rcx # <addr>
               	movabsq	$0x100000001b3, %rsi    # imm = 0x100000001B3
               	xorl	%eax, %eax
               	movzbq	(%rsp,%rax), %rdi
               	xorq	%rdi, %rcx
               	imulq	%rsi, %rcx
               	incq	%rax
               	cmpl	$0x20, %eax
               	jl	<addr>
               	movq	%rcx, <rip> # <addr>
               	vmovdqu	-0x150(%rbp), %xmm0
               	vmovdqu	-0x190(%rbp), %xmm1
               	vcmpgess	%xmm1, %xmm0, %xmm0
               	vmovups	%xmm0, (%rsp)
               	movq	<rip>, %rcx # <addr>
               	movabsq	$0x100000001b3, %rsi    # imm = 0x100000001B3
               	xorl	%eax, %eax
               	movzbq	(%rsp,%rax), %rdi
               	xorq	%rdi, %rcx
               	imulq	%rsi, %rcx
               	incq	%rax
               	cmpl	$0x10, %eax
               	jl	<addr>
               	movq	%rcx, <rip> # <addr>
               	vmovdqu	-0x170(%rbp), %xmm0
               	vmovdqu	-0x1b0(%rbp), %xmm1
               	vcmpgesd	%xmm1, %xmm0, %xmm0
               	vmovups	%xmm0, (%rsp)
               	movq	<rip>, %rcx # <addr>
               	movabsq	$0x100000001b3, %rsi    # imm = 0x100000001B3
               	xorl	%eax, %eax
               	movzbq	(%rsp,%rax), %rdi
               	xorq	%rdi, %rcx
               	imulq	%rsi, %rcx
               	incq	%rax
               	cmpl	$0x10, %eax
               	jl	<addr>
               	movq	%rcx, <rip> # <addr>
               	movl	$0x3d, %edi
               	vzeroupper
               	callq	<addr>
               	movl	%eax, %ecx
               	andl	$0x1, %ecx
               	testl	%ecx, %ecx
               	sete	%cl
               	movzbq	%cl, %rcx
               	testl	%ecx, %ecx
               	sete	%cl
               	movzbq	%cl, %rcx
               	movl	%eax, %edx
               	andl	$0x4, %edx
               	testl	%edx, %edx
               	sete	%dl
               	movzbq	%dl, %rdx
               	testl	%edx, %edx
               	sete	%dl
               	movzbq	%dl, %rdx
               	shll	%edx
               	orl	%edx, %ecx
               	movl	%eax, %edx
               	andl	$0x8, %edx
               	testl	%edx, %edx
               	sete	%dl
               	movzbq	%dl, %rdx
               	testl	%edx, %edx
               	sete	%dl
               	movzbq	%dl, %rdx
               	shll	$0x2, %edx
               	orl	%edx, %ecx
               	movl	%eax, %edx
               	andl	$0x10, %edx
               	testl	%edx, %edx
               	sete	%dl
               	movzbq	%dl, %rdx
               	testl	%edx, %edx
               	sete	%dl
               	movzbq	%dl, %rdx
               	shll	$0x3, %edx
               	orl	%edx, %ecx
               	andl	$0x20, %eax
               	testl	%eax, %eax
               	sete	%al
               	movzbq	%al, %rax
               	testl	%eax, %eax
               	sete	%al
               	movzbq	%al, %rax
               	shll	$0x4, %eax
               	orl	%eax, %ecx
               	movl	%ecx, -0x128(%rbp)
               	movq	<rip>, %rcx # <addr>
               	movabsq	$0x100000001b3, %rsi    # imm = 0x100000001B3
               	xorl	%eax, %eax
               	movzbq	-0x128(%rbp,%rax), %rdi
               	xorq	%rdi, %rcx
               	imulq	%rsi, %rcx
               	incq	%rax
               	cmpl	$0x4, %eax
               	jl	<addr>
               	movq	%rcx, <rip> # <addr>
               	movl	$0x3d, %edi
               	vzeroupper
               	callq	<addr>
               	vmovups	-0x150(%rbp), %ymm14
               	vmovups	-0x190(%rbp), %ymm15
               	vcmpgtps	%ymm15, %ymm14, %ymm0
               	vmovups	%ymm0, (%rsp)
               	movq	<rip>, %rcx # <addr>
               	movabsq	$0x100000001b3, %rsi    # imm = 0x100000001B3
               	xorl	%eax, %eax
               	movzbq	(%rsp,%rax), %rdi
               	xorq	%rdi, %rcx
               	imulq	%rsi, %rcx
               	incq	%rax
               	cmpl	$0x20, %eax
               	jl	<addr>
               	movq	%rcx, <rip> # <addr>
               	vmovups	-0x170(%rbp), %ymm14
               	vmovups	-0x1b0(%rbp), %ymm15
               	vcmpgtpd	%ymm15, %ymm14, %ymm0
               	vmovups	%ymm0, (%rsp)
               	movq	<rip>, %rcx # <addr>
               	movabsq	$0x100000001b3, %rsi    # imm = 0x100000001B3
               	xorl	%eax, %eax
               	movzbq	(%rsp,%rax), %rdi
               	xorq	%rdi, %rcx
               	imulq	%rsi, %rcx
               	incq	%rax
               	cmpl	$0x20, %eax
               	jl	<addr>
               	movq	%rcx, <rip> # <addr>
               	vmovdqu	-0x150(%rbp), %xmm0
               	vmovdqu	-0x190(%rbp), %xmm1
               	vcmpgtss	%xmm1, %xmm0, %xmm0
               	vmovups	%xmm0, (%rsp)
               	movq	<rip>, %rcx # <addr>
               	movabsq	$0x100000001b3, %rsi    # imm = 0x100000001B3
               	xorl	%eax, %eax
               	movzbq	(%rsp,%rax), %rdi
               	xorq	%rdi, %rcx
               	imulq	%rsi, %rcx
               	incq	%rax
               	cmpl	$0x10, %eax
               	jl	<addr>
               	movq	%rcx, <rip> # <addr>
               	vmovdqu	-0x170(%rbp), %xmm0
               	vmovdqu	-0x1b0(%rbp), %xmm1
               	vcmpgtsd	%xmm1, %xmm0, %xmm0
               	vmovups	%xmm0, (%rsp)
               	movq	<rip>, %rcx # <addr>
               	movabsq	$0x100000001b3, %rsi    # imm = 0x100000001B3
               	xorl	%eax, %eax
               	movzbq	(%rsp,%rax), %rdi
               	xorq	%rdi, %rcx
               	imulq	%rsi, %rcx
               	incq	%rax
               	cmpl	$0x10, %eax
               	jl	<addr>
               	movq	%rcx, <rip> # <addr>
               	movl	$0x3d, %edi
               	vzeroupper
               	callq	<addr>
               	movl	%eax, %ecx
               	andl	$0x1, %ecx
               	testl	%ecx, %ecx
               	sete	%cl
               	movzbq	%cl, %rcx
               	testl	%ecx, %ecx
               	sete	%cl
               	movzbq	%cl, %rcx
               	movl	%eax, %edx
               	andl	$0x4, %edx
               	testl	%edx, %edx
               	sete	%dl
               	movzbq	%dl, %rdx
               	testl	%edx, %edx
               	sete	%dl
               	movzbq	%dl, %rdx
               	shll	%edx
               	orl	%edx, %ecx
               	movl	%eax, %edx
               	andl	$0x8, %edx
               	testl	%edx, %edx
               	sete	%dl
               	movzbq	%dl, %rdx
               	testl	%edx, %edx
               	sete	%dl
               	movzbq	%dl, %rdx
               	shll	$0x2, %edx
               	orl	%edx, %ecx
               	movl	%eax, %edx
               	andl	$0x10, %edx
               	testl	%edx, %edx
               	sete	%dl
               	movzbq	%dl, %rdx
               	testl	%edx, %edx
               	sete	%dl
               	movzbq	%dl, %rdx
               	shll	$0x3, %edx
               	orl	%edx, %ecx
               	andl	$0x20, %eax
               	testl	%eax, %eax
               	sete	%al
               	movzbq	%al, %rax
               	testl	%eax, %eax
               	sete	%al
               	movzbq	%al, %rax
               	shll	$0x4, %eax
               	orl	%eax, %ecx
               	movl	%ecx, -0x128(%rbp)
               	movq	<rip>, %rcx # <addr>
               	movabsq	$0x100000001b3, %rsi    # imm = 0x100000001B3
               	xorl	%eax, %eax
               	movzbq	-0x128(%rbp,%rax), %rdi
               	xorq	%rdi, %rcx
               	imulq	%rsi, %rcx
               	incq	%rax
               	cmpl	$0x4, %eax
               	jl	<addr>
               	movq	%rcx, <rip> # <addr>
               	movl	$0x3d, %edi
               	vzeroupper
               	callq	<addr>
               	vmovups	-0x150(%rbp), %ymm14
               	vmovups	-0x190(%rbp), %ymm15
               	vcmptrueps	%ymm15, %ymm14, %ymm0
               	vmovups	%ymm0, (%rsp)
               	movq	<rip>, %rcx # <addr>
               	movabsq	$0x100000001b3, %rsi    # imm = 0x100000001B3
               	xorl	%eax, %eax
               	movzbq	(%rsp,%rax), %rdi
               	xorq	%rdi, %rcx
               	imulq	%rsi, %rcx
               	incq	%rax
               	cmpl	$0x20, %eax
               	jl	<addr>
               	movq	%rcx, <rip> # <addr>
               	vmovups	-0x170(%rbp), %ymm14
               	vmovups	-0x1b0(%rbp), %ymm15
               	vcmptruepd	%ymm15, %ymm14, %ymm0
               	vmovups	%ymm0, (%rsp)
               	movq	<rip>, %rcx # <addr>
               	movabsq	$0x100000001b3, %rsi    # imm = 0x100000001B3
               	xorl	%eax, %eax
               	movzbq	(%rsp,%rax), %rdi
               	xorq	%rdi, %rcx
               	imulq	%rsi, %rcx
               	incq	%rax
               	cmpl	$0x20, %eax
               	jl	<addr>
               	movq	%rcx, <rip> # <addr>
               	vmovdqu	-0x150(%rbp), %xmm0
               	vmovdqu	-0x190(%rbp), %xmm1
               	vcmptruess	%xmm1, %xmm0, %xmm0
               	vmovups	%xmm0, (%rsp)
               	movq	<rip>, %rcx # <addr>
               	movabsq	$0x100000001b3, %rsi    # imm = 0x100000001B3
               	xorl	%eax, %eax
               	movzbq	(%rsp,%rax), %rdi
               	xorq	%rdi, %rcx
               	imulq	%rsi, %rcx
               	incq	%rax
               	cmpl	$0x10, %eax
               	jl	<addr>
               	movq	%rcx, <rip> # <addr>
               	vmovdqu	-0x170(%rbp), %xmm0
               	vmovdqu	-0x1b0(%rbp), %xmm1
               	vcmptruesd	%xmm1, %xmm0, %xmm0
               	vmovups	%xmm0, (%rsp)
               	movq	<rip>, %rcx # <addr>
               	movabsq	$0x100000001b3, %rsi    # imm = 0x100000001B3
               	xorl	%eax, %eax
               	movzbq	(%rsp,%rax), %rdi
               	xorq	%rdi, %rcx
               	imulq	%rsi, %rcx
               	incq	%rax
               	cmpl	$0x10, %eax
               	jl	<addr>
               	movq	%rcx, <rip> # <addr>
               	movl	$0x3d, %edi
               	vzeroupper
               	callq	<addr>
               	movl	%eax, %ecx
               	andl	$0x1, %ecx
               	testl	%ecx, %ecx
               	sete	%cl
               	movzbq	%cl, %rcx
               	testl	%ecx, %ecx
               	sete	%cl
               	movzbq	%cl, %rcx
               	movl	%eax, %edx
               	andl	$0x4, %edx
               	testl	%edx, %edx
               	sete	%dl
               	movzbq	%dl, %rdx
               	testl	%edx, %edx
               	sete	%dl
               	movzbq	%dl, %rdx
               	shll	%edx
               	orl	%edx, %ecx
               	movl	%eax, %edx
               	andl	$0x8, %edx
               	testl	%edx, %edx
               	sete	%dl
               	movzbq	%dl, %rdx
               	testl	%edx, %edx
               	sete	%dl
               	movzbq	%dl, %rdx
               	shll	$0x2, %edx
               	orl	%edx, %ecx
               	movl	%eax, %edx
               	andl	$0x10, %edx
               	testl	%edx, %edx
               	sete	%dl
               	movzbq	%dl, %rdx
               	testl	%edx, %edx
               	sete	%dl
               	movzbq	%dl, %rdx
               	shll	$0x3, %edx
               	orl	%edx, %ecx
               	andl	$0x20, %eax
               	testl	%eax, %eax
               	sete	%al
               	movzbq	%al, %rax
               	testl	%eax, %eax
               	sete	%al
               	movzbq	%al, %rax
               	shll	$0x4, %eax
               	orl	%eax, %ecx
               	movl	%ecx, -0x128(%rbp)
               	movq	<rip>, %rcx # <addr>
               	movabsq	$0x100000001b3, %rsi    # imm = 0x100000001B3
               	xorl	%eax, %eax
               	movzbq	-0x128(%rbp,%rax), %rdi
               	xorq	%rdi, %rcx
               	imulq	%rsi, %rcx
               	incq	%rax
               	cmpl	$0x4, %eax
               	jl	<addr>
               	movq	%rcx, <rip> # <addr>
               	movl	$0x3d, %edi
               	vzeroupper
               	callq	<addr>
               	vmovups	-0x150(%rbp), %ymm14
               	vmovups	-0x190(%rbp), %ymm15
               	vcmpeq_osps	%ymm15, %ymm14, %ymm0
               	vmovups	%ymm0, (%rsp)
               	movq	<rip>, %rcx # <addr>
               	movabsq	$0x100000001b3, %rsi    # imm = 0x100000001B3
               	xorl	%eax, %eax
               	movzbq	(%rsp,%rax), %rdi
               	xorq	%rdi, %rcx
               	imulq	%rsi, %rcx
               	incq	%rax
               	cmpl	$0x20, %eax
               	jl	<addr>
               	movq	%rcx, <rip> # <addr>
               	vmovups	-0x170(%rbp), %ymm14
               	vmovups	-0x1b0(%rbp), %ymm15
               	vcmpeq_ospd	%ymm15, %ymm14, %ymm0
               	vmovups	%ymm0, (%rsp)
               	movq	<rip>, %rcx # <addr>
               	movabsq	$0x100000001b3, %rsi    # imm = 0x100000001B3
               	xorl	%eax, %eax
               	movzbq	(%rsp,%rax), %rdi
               	xorq	%rdi, %rcx
               	imulq	%rsi, %rcx
               	incq	%rax
               	cmpl	$0x20, %eax
               	jl	<addr>
               	movq	%rcx, <rip> # <addr>
               	vmovdqu	-0x150(%rbp), %xmm0
               	vmovdqu	-0x190(%rbp), %xmm1
               	vcmpeq_osss	%xmm1, %xmm0, %xmm0
               	vmovups	%xmm0, (%rsp)
               	movq	<rip>, %rcx # <addr>
               	movabsq	$0x100000001b3, %rsi    # imm = 0x100000001B3
               	xorl	%eax, %eax
               	movzbq	(%rsp,%rax), %rdi
               	xorq	%rdi, %rcx
               	imulq	%rsi, %rcx
               	incq	%rax
               	cmpl	$0x10, %eax
               	jl	<addr>
               	movq	%rcx, <rip> # <addr>
               	vmovdqu	-0x170(%rbp), %xmm0
               	vmovdqu	-0x1b0(%rbp), %xmm1
               	vcmpeq_ossd	%xmm1, %xmm0, %xmm0
               	vmovups	%xmm0, (%rsp)
               	movq	<rip>, %rcx # <addr>
               	movabsq	$0x100000001b3, %rsi    # imm = 0x100000001B3
               	xorl	%eax, %eax
               	movzbq	(%rsp,%rax), %rdi
               	xorq	%rdi, %rcx
               	imulq	%rsi, %rcx
               	incq	%rax
               	cmpl	$0x10, %eax
               	jl	<addr>
               	movq	%rcx, <rip> # <addr>
               	movl	$0x3d, %edi
               	vzeroupper
               	callq	<addr>
               	movl	%eax, %ecx
               	andl	$0x1, %ecx
               	testl	%ecx, %ecx
               	sete	%cl
               	movzbq	%cl, %rcx
               	testl	%ecx, %ecx
               	sete	%cl
               	movzbq	%cl, %rcx
               	movl	%eax, %edx
               	andl	$0x4, %edx
               	testl	%edx, %edx
               	sete	%dl
               	movzbq	%dl, %rdx
               	testl	%edx, %edx
               	sete	%dl
               	movzbq	%dl, %rdx
               	shll	%edx
               	orl	%edx, %ecx
               	movl	%eax, %edx
               	andl	$0x8, %edx
               	testl	%edx, %edx
               	sete	%dl
               	movzbq	%dl, %rdx
               	testl	%edx, %edx
               	sete	%dl
               	movzbq	%dl, %rdx
               	shll	$0x2, %edx
               	orl	%edx, %ecx
               	movl	%eax, %edx
               	andl	$0x10, %edx
               	testl	%edx, %edx
               	sete	%dl
               	movzbq	%dl, %rdx
               	testl	%edx, %edx
               	sete	%dl
               	movzbq	%dl, %rdx
               	shll	$0x3, %edx
               	orl	%edx, %ecx
               	andl	$0x20, %eax
               	testl	%eax, %eax
               	sete	%al
               	movzbq	%al, %rax
               	testl	%eax, %eax
               	sete	%al
               	movzbq	%al, %rax
               	shll	$0x4, %eax
               	orl	%eax, %ecx
               	movl	%ecx, -0x128(%rbp)
               	movq	<rip>, %rcx # <addr>
               	movabsq	$0x100000001b3, %rsi    # imm = 0x100000001B3
               	xorl	%eax, %eax
               	movzbq	-0x128(%rbp,%rax), %rdi
               	xorq	%rdi, %rcx
               	imulq	%rsi, %rcx
               	incq	%rax
               	cmpl	$0x4, %eax
               	jl	<addr>
               	movq	%rcx, <rip> # <addr>
               	movl	$0x3d, %edi
               	vzeroupper
               	callq	<addr>
               	vmovups	-0x150(%rbp), %ymm14
               	vmovups	-0x190(%rbp), %ymm15
               	vcmplt_oqps	%ymm15, %ymm14, %ymm0
               	vmovups	%ymm0, (%rsp)
               	movq	<rip>, %rcx # <addr>
               	movabsq	$0x100000001b3, %rsi    # imm = 0x100000001B3
               	xorl	%eax, %eax
               	movzbq	(%rsp,%rax), %rdi
               	xorq	%rdi, %rcx
               	imulq	%rsi, %rcx
               	incq	%rax
               	cmpl	$0x20, %eax
               	jl	<addr>
               	movq	%rcx, <rip> # <addr>
               	vmovups	-0x170(%rbp), %ymm14
               	vmovups	-0x1b0(%rbp), %ymm15
               	vcmplt_oqpd	%ymm15, %ymm14, %ymm0
               	vmovups	%ymm0, (%rsp)
               	movq	<rip>, %rcx # <addr>
               	movabsq	$0x100000001b3, %rsi    # imm = 0x100000001B3
               	xorl	%eax, %eax
               	movzbq	(%rsp,%rax), %rdi
               	xorq	%rdi, %rcx
               	imulq	%rsi, %rcx
               	incq	%rax
               	cmpl	$0x20, %eax
               	jl	<addr>
               	movq	%rcx, <rip> # <addr>
               	vmovdqu	-0x150(%rbp), %xmm0
               	vmovdqu	-0x190(%rbp), %xmm1
               	vcmplt_oqss	%xmm1, %xmm0, %xmm0
               	vmovups	%xmm0, (%rsp)
               	movq	<rip>, %rcx # <addr>
               	movabsq	$0x100000001b3, %rsi    # imm = 0x100000001B3
               	xorl	%eax, %eax
               	movzbq	(%rsp,%rax), %rdi
               	xorq	%rdi, %rcx
               	imulq	%rsi, %rcx
               	incq	%rax
               	cmpl	$0x10, %eax
               	jl	<addr>
               	movq	%rcx, <rip> # <addr>
               	vmovdqu	-0x170(%rbp), %xmm0
               	vmovdqu	-0x1b0(%rbp), %xmm1
               	vcmplt_oqsd	%xmm1, %xmm0, %xmm0
               	vmovups	%xmm0, (%rsp)
               	movq	<rip>, %rcx # <addr>
               	movabsq	$0x100000001b3, %rsi    # imm = 0x100000001B3
               	xorl	%eax, %eax
               	movzbq	(%rsp,%rax), %rdi
               	xorq	%rdi, %rcx
               	imulq	%rsi, %rcx
               	incq	%rax
               	cmpl	$0x10, %eax
               	jl	<addr>
               	movq	%rcx, <rip> # <addr>
               	movl	$0x3d, %edi
               	vzeroupper
               	callq	<addr>
               	movl	%eax, %ecx
               	andl	$0x1, %ecx
               	testl	%ecx, %ecx
               	sete	%cl
               	movzbq	%cl, %rcx
               	testl	%ecx, %ecx
               	sete	%cl
               	movzbq	%cl, %rcx
               	movl	%eax, %edx
               	andl	$0x4, %edx
               	testl	%edx, %edx
               	sete	%dl
               	movzbq	%dl, %rdx
               	testl	%edx, %edx
               	sete	%dl
               	movzbq	%dl, %rdx
               	shll	%edx
               	orl	%edx, %ecx
               	movl	%eax, %edx
               	andl	$0x8, %edx
               	testl	%edx, %edx
               	sete	%dl
               	movzbq	%dl, %rdx
               	testl	%edx, %edx
               	sete	%dl
               	movzbq	%dl, %rdx
               	shll	$0x2, %edx
               	orl	%edx, %ecx
               	movl	%eax, %edx
               	andl	$0x10, %edx
               	testl	%edx, %edx
               	sete	%dl
               	movzbq	%dl, %rdx
               	testl	%edx, %edx
               	sete	%dl
               	movzbq	%dl, %rdx
               	shll	$0x3, %edx
               	orl	%edx, %ecx
               	andl	$0x20, %eax
               	testl	%eax, %eax
               	sete	%al
               	movzbq	%al, %rax
               	testl	%eax, %eax
               	sete	%al
               	movzbq	%al, %rax
               	shll	$0x4, %eax
               	orl	%eax, %ecx
               	movl	%ecx, -0x128(%rbp)
               	movq	<rip>, %rcx # <addr>
               	movabsq	$0x100000001b3, %rsi    # imm = 0x100000001B3
               	xorl	%eax, %eax
               	movzbq	-0x128(%rbp,%rax), %rdi
               	xorq	%rdi, %rcx
               	imulq	%rsi, %rcx
               	incq	%rax
               	cmpl	$0x4, %eax
               	jl	<addr>
               	movq	%rcx, <rip> # <addr>
               	movl	$0x3d, %edi
               	vzeroupper
               	callq	<addr>
               	vmovups	-0x150(%rbp), %ymm14
               	vmovups	-0x190(%rbp), %ymm15
               	vcmple_oqps	%ymm15, %ymm14, %ymm0
               	vmovups	%ymm0, (%rsp)
               	movq	<rip>, %rcx # <addr>
               	movabsq	$0x100000001b3, %rsi    # imm = 0x100000001B3
               	xorl	%eax, %eax
               	movzbq	(%rsp,%rax), %rdi
               	xorq	%rdi, %rcx
               	imulq	%rsi, %rcx
               	incq	%rax
               	cmpl	$0x20, %eax
               	jl	<addr>
               	movq	%rcx, <rip> # <addr>
               	vmovups	-0x170(%rbp), %ymm14
               	vmovups	-0x1b0(%rbp), %ymm15
               	vcmple_oqpd	%ymm15, %ymm14, %ymm0
               	vmovups	%ymm0, (%rsp)
               	movq	<rip>, %rcx # <addr>
               	movabsq	$0x100000001b3, %rsi    # imm = 0x100000001B3
               	xorl	%eax, %eax
               	movzbq	(%rsp,%rax), %rdi
               	xorq	%rdi, %rcx
               	imulq	%rsi, %rcx
               	incq	%rax
               	cmpl	$0x20, %eax
               	jl	<addr>
               	movq	%rcx, <rip> # <addr>
               	vmovdqu	-0x150(%rbp), %xmm0
               	vmovdqu	-0x190(%rbp), %xmm1
               	vcmple_oqss	%xmm1, %xmm0, %xmm0
               	vmovups	%xmm0, (%rsp)
               	movq	<rip>, %rcx # <addr>
               	movabsq	$0x100000001b3, %rsi    # imm = 0x100000001B3
               	xorl	%eax, %eax
               	movzbq	(%rsp,%rax), %rdi
               	xorq	%rdi, %rcx
               	imulq	%rsi, %rcx
               	incq	%rax
               	cmpl	$0x10, %eax
               	jl	<addr>
               	movq	%rcx, <rip> # <addr>
               	vmovdqu	-0x170(%rbp), %xmm0
               	vmovdqu	-0x1b0(%rbp), %xmm1
               	vcmple_oqsd	%xmm1, %xmm0, %xmm0
               	vmovups	%xmm0, (%rsp)
               	movq	<rip>, %rcx # <addr>
               	movabsq	$0x100000001b3, %rsi    # imm = 0x100000001B3
               	xorl	%eax, %eax
               	movzbq	(%rsp,%rax), %rdi
               	xorq	%rdi, %rcx
               	imulq	%rsi, %rcx
               	incq	%rax
               	cmpl	$0x10, %eax
               	jl	<addr>
               	movq	%rcx, <rip> # <addr>
               	movl	$0x3d, %edi
               	vzeroupper
               	callq	<addr>
               	movl	%eax, %ecx
               	andl	$0x1, %ecx
               	testl	%ecx, %ecx
               	sete	%cl
               	movzbq	%cl, %rcx
               	testl	%ecx, %ecx
               	sete	%cl
               	movzbq	%cl, %rcx
               	movl	%eax, %edx
               	andl	$0x4, %edx
               	testl	%edx, %edx
               	sete	%dl
               	movzbq	%dl, %rdx
               	testl	%edx, %edx
               	sete	%dl
               	movzbq	%dl, %rdx
               	shll	%edx
               	orl	%edx, %ecx
               	movl	%eax, %edx
               	andl	$0x8, %edx
               	testl	%edx, %edx
               	sete	%dl
               	movzbq	%dl, %rdx
               	testl	%edx, %edx
               	sete	%dl
               	movzbq	%dl, %rdx
               	shll	$0x2, %edx
               	orl	%edx, %ecx
               	movl	%eax, %edx
               	andl	$0x10, %edx
               	testl	%edx, %edx
               	sete	%dl
               	movzbq	%dl, %rdx
               	testl	%edx, %edx
               	sete	%dl
               	movzbq	%dl, %rdx
               	shll	$0x3, %edx
               	orl	%edx, %ecx
               	andl	$0x20, %eax
               	testl	%eax, %eax
               	sete	%al
               	movzbq	%al, %rax
               	testl	%eax, %eax
               	sete	%al
               	movzbq	%al, %rax
               	shll	$0x4, %eax
               	orl	%eax, %ecx
               	movl	%ecx, -0x128(%rbp)
               	movq	<rip>, %rcx # <addr>
               	movabsq	$0x100000001b3, %rsi    # imm = 0x100000001B3
               	xorl	%eax, %eax
               	movzbq	-0x128(%rbp,%rax), %rdi
               	xorq	%rdi, %rcx
               	imulq	%rsi, %rcx
               	incq	%rax
               	cmpl	$0x4, %eax
               	jl	<addr>
               	movq	%rcx, <rip> # <addr>
               	movl	$0x3d, %edi
               	vzeroupper
               	callq	<addr>
               	vmovups	-0x150(%rbp), %ymm14
               	vmovups	-0x190(%rbp), %ymm15
               	vcmpunord_sps	%ymm15, %ymm14, %ymm0
               	vmovups	%ymm0, (%rsp)
               	movq	<rip>, %rcx # <addr>
               	movabsq	$0x100000001b3, %rsi    # imm = 0x100000001B3
               	xorl	%eax, %eax
               	movzbq	(%rsp,%rax), %rdi
               	xorq	%rdi, %rcx
               	imulq	%rsi, %rcx
               	incq	%rax
               	cmpl	$0x20, %eax
               	jl	<addr>
               	movq	%rcx, <rip> # <addr>
               	vmovups	-0x170(%rbp), %ymm14
               	vmovups	-0x1b0(%rbp), %ymm15
               	vcmpunord_spd	%ymm15, %ymm14, %ymm0
               	vmovups	%ymm0, (%rsp)
               	movq	<rip>, %rcx # <addr>
               	movabsq	$0x100000001b3, %rsi    # imm = 0x100000001B3
               	xorl	%eax, %eax
               	movzbq	(%rsp,%rax), %rdi
               	xorq	%rdi, %rcx
               	imulq	%rsi, %rcx
               	incq	%rax
               	cmpl	$0x20, %eax
               	jl	<addr>
               	movq	%rcx, <rip> # <addr>
               	vmovdqu	-0x150(%rbp), %xmm0
               	vmovdqu	-0x190(%rbp), %xmm1
               	vcmpunord_sss	%xmm1, %xmm0, %xmm0
               	vmovups	%xmm0, (%rsp)
               	movq	<rip>, %rcx # <addr>
               	movabsq	$0x100000001b3, %rsi    # imm = 0x100000001B3
               	xorl	%eax, %eax
               	movzbq	(%rsp,%rax), %rdi
               	xorq	%rdi, %rcx
               	imulq	%rsi, %rcx
               	incq	%rax
               	cmpl	$0x10, %eax
               	jl	<addr>
               	movq	%rcx, <rip> # <addr>
               	vmovdqu	-0x170(%rbp), %xmm0
               	vmovdqu	-0x1b0(%rbp), %xmm1
               	vcmpunord_ssd	%xmm1, %xmm0, %xmm0
               	vmovups	%xmm0, (%rsp)
               	movq	<rip>, %rcx # <addr>
               	movabsq	$0x100000001b3, %rsi    # imm = 0x100000001B3
               	xorl	%eax, %eax
               	movzbq	(%rsp,%rax), %rdi
               	xorq	%rdi, %rcx
               	imulq	%rsi, %rcx
               	incq	%rax
               	cmpl	$0x10, %eax
               	jl	<addr>
               	movq	%rcx, <rip> # <addr>
               	movl	$0x3d, %edi
               	vzeroupper
               	callq	<addr>
               	movl	%eax, %ecx
               	andl	$0x1, %ecx
               	testl	%ecx, %ecx
               	sete	%cl
               	movzbq	%cl, %rcx
               	testl	%ecx, %ecx
               	sete	%cl
               	movzbq	%cl, %rcx
               	movl	%eax, %edx
               	andl	$0x4, %edx
               	testl	%edx, %edx
               	sete	%dl
               	movzbq	%dl, %rdx
               	testl	%edx, %edx
               	sete	%dl
               	movzbq	%dl, %rdx
               	shll	%edx
               	orl	%edx, %ecx
               	movl	%eax, %edx
               	andl	$0x8, %edx
               	testl	%edx, %edx
               	sete	%dl
               	movzbq	%dl, %rdx
               	testl	%edx, %edx
               	sete	%dl
               	movzbq	%dl, %rdx
               	shll	$0x2, %edx
               	orl	%edx, %ecx
               	movl	%eax, %edx
               	andl	$0x10, %edx
               	testl	%edx, %edx
               	sete	%dl
               	movzbq	%dl, %rdx
               	testl	%edx, %edx
               	sete	%dl
               	movzbq	%dl, %rdx
               	shll	$0x3, %edx
               	orl	%edx, %ecx
               	andl	$0x20, %eax
               	testl	%eax, %eax
               	sete	%al
               	movzbq	%al, %rax
               	testl	%eax, %eax
               	sete	%al
               	movzbq	%al, %rax
               	shll	$0x4, %eax
               	orl	%eax, %ecx
               	movl	%ecx, -0x128(%rbp)
               	movq	<rip>, %rcx # <addr>
               	movabsq	$0x100000001b3, %rsi    # imm = 0x100000001B3
               	xorl	%eax, %eax
               	movzbq	-0x128(%rbp,%rax), %rdi
               	xorq	%rdi, %rcx
               	imulq	%rsi, %rcx
               	incq	%rax
               	cmpl	$0x4, %eax
               	jl	<addr>
               	movq	%rcx, <rip> # <addr>
               	movl	$0x3d, %edi
               	vzeroupper
               	callq	<addr>
               	vmovups	-0x150(%rbp), %ymm14
               	vmovups	-0x190(%rbp), %ymm15
               	vcmpneq_usps	%ymm15, %ymm14, %ymm0
               	vmovups	%ymm0, (%rsp)
               	movq	<rip>, %rdi # <addr>
               	leaq	(%rsp), %rsi
               	movl	$0x20, %edx
               	vzeroupper
               	callq	<addr>
               	movq	%rax, <rip> # <addr>
               	vmovups	-0x170(%rbp), %ymm14
               	vmovups	-0x1b0(%rbp), %ymm15
               	vcmpneq_uspd	%ymm15, %ymm14, %ymm0
               	vmovups	%ymm0, (%rsp)
               	movq	<rip>, %rdi # <addr>
               	leaq	(%rsp), %rsi
               	movl	$0x20, %edx
               	vzeroupper
               	callq	<addr>
               	movq	%rax, <rip> # <addr>
               	vmovdqu	-0x150(%rbp), %xmm0
               	vmovdqu	-0x190(%rbp), %xmm1
               	vcmpneq_usss	%xmm1, %xmm0, %xmm0
               	vmovups	%xmm0, (%rsp)
               	movq	<rip>, %rdi # <addr>
               	leaq	(%rsp), %rsi
               	movl	$0x10, %edx
               	vzeroupper
               	callq	<addr>
               	movq	%rax, <rip> # <addr>
               	vmovdqu	-0x170(%rbp), %xmm0
               	vmovdqu	-0x1b0(%rbp), %xmm1
               	vcmpneq_ussd	%xmm1, %xmm0, %xmm0
               	vmovups	%xmm0, (%rsp)
               	movq	<rip>, %rdi # <addr>
               	leaq	(%rsp), %rsi
               	movl	$0x10, %edx
               	vzeroupper
               	callq	<addr>
               	movq	%rax, <rip> # <addr>
               	movl	$0x3d, %edi
               	callq	<addr>
               	movl	%eax, %ecx
               	andl	$0x1, %ecx
               	testl	%ecx, %ecx
               	sete	%cl
               	movzbq	%cl, %rcx
               	testl	%ecx, %ecx
               	sete	%cl
               	movzbq	%cl, %rcx
               	movl	%eax, %edx
               	andl	$0x4, %edx
               	testl	%edx, %edx
               	sete	%dl
               	movzbq	%dl, %rdx
               	testl	%edx, %edx
               	sete	%dl
               	movzbq	%dl, %rdx
               	shll	%edx
               	orl	%edx, %ecx
               	movl	%eax, %edx
               	andl	$0x8, %edx
               	testl	%edx, %edx
               	sete	%dl
               	movzbq	%dl, %rdx
               	testl	%edx, %edx
               	sete	%dl
               	movzbq	%dl, %rdx
               	shll	$0x2, %edx
               	orl	%edx, %ecx
               	movl	%eax, %edx
               	andl	$0x10, %edx
               	testl	%edx, %edx
               	sete	%dl
               	movzbq	%dl, %rdx
               	testl	%edx, %edx
               	sete	%dl
               	movzbq	%dl, %rdx
               	shll	$0x3, %edx
               	orl	%edx, %ecx
               	andl	$0x20, %eax
               	testl	%eax, %eax
               	sete	%al
               	movzbq	%al, %rax
               	testl	%eax, %eax
               	sete	%al
               	movzbq	%al, %rax
               	shll	$0x4, %eax
               	orl	%eax, %ecx
               	movl	%ecx, -0x128(%rbp)
               	movq	<rip>, %rdi # <addr>
               	leaq	-0x128(%rbp), %rsi
               	movl	$0x4, %edx
               	callq	<addr>
               	movq	%rax, <rip> # <addr>
               	movl	$0x3d, %edi
               	callq	<addr>
               	vmovups	-0x150(%rbp), %ymm14
               	vmovups	-0x190(%rbp), %ymm15
               	vcmpnlt_uqps	%ymm15, %ymm14, %ymm0
               	vmovups	%ymm0, (%rsp)
               	movq	<rip>, %rdi # <addr>
               	leaq	(%rsp), %rsi
               	movl	$0x20, %edx
               	vzeroupper
               	callq	<addr>
               	movq	%rax, <rip> # <addr>
               	vmovups	-0x170(%rbp), %ymm14
               	vmovups	-0x1b0(%rbp), %ymm15
               	vcmpnlt_uqpd	%ymm15, %ymm14, %ymm0
               	vmovups	%ymm0, (%rsp)
               	movq	<rip>, %rdi # <addr>
               	leaq	(%rsp), %rsi
               	movl	$0x20, %edx
               	vzeroupper
               	callq	<addr>
               	movq	%rax, <rip> # <addr>
               	vmovdqu	-0x150(%rbp), %xmm0
               	vmovdqu	-0x190(%rbp), %xmm1
               	vcmpnlt_uqss	%xmm1, %xmm0, %xmm0
               	vmovups	%xmm0, (%rsp)
               	movq	<rip>, %rdi # <addr>
               	leaq	(%rsp), %rsi
               	movl	$0x10, %edx
               	vzeroupper
               	callq	<addr>
               	movq	%rax, <rip> # <addr>
               	vmovdqu	-0x170(%rbp), %xmm0
               	vmovdqu	-0x1b0(%rbp), %xmm1
               	vcmpnlt_uqsd	%xmm1, %xmm0, %xmm0
               	vmovups	%xmm0, (%rsp)
               	movq	<rip>, %rdi # <addr>
               	leaq	(%rsp), %rsi
               	movl	$0x10, %edx
               	vzeroupper
               	callq	<addr>
               	movq	%rax, <rip> # <addr>
               	movl	$0x3d, %edi
               	callq	<addr>
               	movl	%eax, %ecx
               	andl	$0x1, %ecx
               	testl	%ecx, %ecx
               	sete	%cl
               	movzbq	%cl, %rcx
               	testl	%ecx, %ecx
               	sete	%cl
               	movzbq	%cl, %rcx
               	movl	%eax, %edx
               	andl	$0x4, %edx
               	testl	%edx, %edx
               	sete	%dl
               	movzbq	%dl, %rdx
               	testl	%edx, %edx
               	sete	%dl
               	movzbq	%dl, %rdx
               	shll	%edx
               	orl	%edx, %ecx
               	movl	%eax, %edx
               	andl	$0x8, %edx
               	testl	%edx, %edx
               	sete	%dl
               	movzbq	%dl, %rdx
               	testl	%edx, %edx
               	sete	%dl
               	movzbq	%dl, %rdx
               	shll	$0x2, %edx
               	orl	%edx, %ecx
               	movl	%eax, %edx
               	andl	$0x10, %edx
               	testl	%edx, %edx
               	sete	%dl
               	movzbq	%dl, %rdx
               	testl	%edx, %edx
               	sete	%dl
               	movzbq	%dl, %rdx
               	shll	$0x3, %edx
               	orl	%edx, %ecx
               	andl	$0x20, %eax
               	testl	%eax, %eax
               	sete	%al
               	movzbq	%al, %rax
               	testl	%eax, %eax
               	sete	%al
               	movzbq	%al, %rax
               	shll	$0x4, %eax
               	orl	%eax, %ecx
               	movl	%ecx, -0x128(%rbp)
               	movq	<rip>, %rdi # <addr>
               	leaq	-0x128(%rbp), %rsi
               	movl	$0x4, %edx
               	callq	<addr>
               	movq	%rax, <rip> # <addr>
               	movl	$0x3d, %edi
               	callq	<addr>
               	vmovups	-0x150(%rbp), %ymm14
               	vmovups	-0x190(%rbp), %ymm15
               	vcmpnle_uqps	%ymm15, %ymm14, %ymm0
               	vmovups	%ymm0, (%rsp)
               	movq	<rip>, %rdi # <addr>
               	leaq	(%rsp), %rsi
               	movl	$0x20, %edx
               	vzeroupper
               	callq	<addr>
               	movq	%rax, <rip> # <addr>
               	vmovups	-0x170(%rbp), %ymm14
               	vmovups	-0x1b0(%rbp), %ymm15
               	vcmpnle_uqpd	%ymm15, %ymm14, %ymm0
               	vmovups	%ymm0, (%rsp)
               	movq	<rip>, %rdi # <addr>
               	leaq	(%rsp), %rsi
               	movl	$0x20, %edx
               	vzeroupper
               	callq	<addr>
               	movq	%rax, <rip> # <addr>
               	vmovdqu	-0x150(%rbp), %xmm0
               	vmovdqu	-0x190(%rbp), %xmm1
               	vcmpnle_uqss	%xmm1, %xmm0, %xmm0
               	vmovups	%xmm0, (%rsp)
               	movq	<rip>, %rdi # <addr>
               	leaq	(%rsp), %rsi
               	movl	$0x10, %edx
               	vzeroupper
               	callq	<addr>
               	movq	%rax, <rip> # <addr>
               	vmovdqu	-0x170(%rbp), %xmm0
               	vmovdqu	-0x1b0(%rbp), %xmm1
               	vcmpnle_uqsd	%xmm1, %xmm0, %xmm0
               	vmovups	%xmm0, (%rsp)
               	movq	<rip>, %rdi # <addr>
               	leaq	(%rsp), %rsi
               	movl	$0x10, %edx
               	vzeroupper
               	callq	<addr>
               	movq	%rax, <rip> # <addr>
               	movl	$0x3d, %edi
               	callq	<addr>
               	movl	%eax, %ecx
               	andl	$0x1, %ecx
               	testl	%ecx, %ecx
               	sete	%cl
               	movzbq	%cl, %rcx
               	testl	%ecx, %ecx
               	sete	%cl
               	movzbq	%cl, %rcx
               	movl	%eax, %edx
               	andl	$0x4, %edx
               	testl	%edx, %edx
               	sete	%dl
               	movzbq	%dl, %rdx
               	testl	%edx, %edx
               	sete	%dl
               	movzbq	%dl, %rdx
               	shll	%edx
               	orl	%edx, %ecx
               	movl	%eax, %edx
               	andl	$0x8, %edx
               	testl	%edx, %edx
               	sete	%dl
               	movzbq	%dl, %rdx
               	testl	%edx, %edx
               	sete	%dl
               	movzbq	%dl, %rdx
               	shll	$0x2, %edx
               	orl	%edx, %ecx
               	movl	%eax, %edx
               	andl	$0x10, %edx
               	testl	%edx, %edx
               	sete	%dl
               	movzbq	%dl, %rdx
               	testl	%edx, %edx
               	sete	%dl
               	movzbq	%dl, %rdx
               	shll	$0x3, %edx
               	orl	%edx, %ecx
               	andl	$0x20, %eax
               	testl	%eax, %eax
               	sete	%al
               	movzbq	%al, %rax
               	testl	%eax, %eax
               	sete	%al
               	movzbq	%al, %rax
               	shll	$0x4, %eax
               	orl	%eax, %ecx
               	movl	%ecx, -0x128(%rbp)
               	movq	<rip>, %rdi # <addr>
               	leaq	-0x128(%rbp), %rsi
               	movl	$0x4, %edx
               	callq	<addr>
               	movq	%rax, <rip> # <addr>
               	movl	$0x3d, %edi
               	callq	<addr>
               	vmovups	-0x150(%rbp), %ymm14
               	vmovups	-0x190(%rbp), %ymm15
               	vcmpord_sps	%ymm15, %ymm14, %ymm0
               	vmovups	%ymm0, (%rsp)
               	movq	<rip>, %rdi # <addr>
               	leaq	(%rsp), %rsi
               	movl	$0x20, %edx
               	vzeroupper
               	callq	<addr>
               	movq	%rax, <rip> # <addr>
               	vmovups	-0x170(%rbp), %ymm14
               	vmovups	-0x1b0(%rbp), %ymm15
               	vcmpord_spd	%ymm15, %ymm14, %ymm0
               	vmovups	%ymm0, (%rsp)
               	movq	<rip>, %rdi # <addr>
               	leaq	(%rsp), %rsi
               	movl	$0x20, %edx
               	vzeroupper
               	callq	<addr>
               	movq	%rax, <rip> # <addr>
               	vmovdqu	-0x150(%rbp), %xmm0
               	vmovdqu	-0x190(%rbp), %xmm1
               	vcmpord_sss	%xmm1, %xmm0, %xmm0
               	vmovups	%xmm0, (%rsp)
               	movq	<rip>, %rdi # <addr>
               	leaq	(%rsp), %rsi
               	movl	$0x10, %edx
               	vzeroupper
               	callq	<addr>
               	movq	%rax, <rip> # <addr>
               	vmovdqu	-0x170(%rbp), %xmm0
               	vmovdqu	-0x1b0(%rbp), %xmm1
               	vcmpord_ssd	%xmm1, %xmm0, %xmm0
               	vmovups	%xmm0, (%rsp)
               	movq	<rip>, %rdi # <addr>
               	leaq	(%rsp), %rsi
               	movl	$0x10, %edx
               	vzeroupper
               	callq	<addr>
               	movq	%rax, <rip> # <addr>
               	movl	$0x3d, %edi
               	callq	<addr>
               	movl	%eax, %ecx
               	andl	$0x1, %ecx
               	testl	%ecx, %ecx
               	sete	%cl
               	movzbq	%cl, %rcx
               	testl	%ecx, %ecx
               	sete	%cl
               	movzbq	%cl, %rcx
               	movl	%eax, %edx
               	andl	$0x4, %edx
               	testl	%edx, %edx
               	sete	%dl
               	movzbq	%dl, %rdx
               	testl	%edx, %edx
               	sete	%dl
               	movzbq	%dl, %rdx
               	shll	%edx
               	orl	%edx, %ecx
               	movl	%eax, %edx
               	andl	$0x8, %edx
               	testl	%edx, %edx
               	sete	%dl
               	movzbq	%dl, %rdx
               	testl	%edx, %edx
               	sete	%dl
               	movzbq	%dl, %rdx
               	shll	$0x2, %edx
               	orl	%edx, %ecx
               	movl	%eax, %edx
               	andl	$0x10, %edx
               	testl	%edx, %edx
               	sete	%dl
               	movzbq	%dl, %rdx
               	testl	%edx, %edx
               	sete	%dl
               	movzbq	%dl, %rdx
               	shll	$0x3, %edx
               	orl	%edx, %ecx
               	andl	$0x20, %eax
               	testl	%eax, %eax
               	sete	%al
               	movzbq	%al, %rax
               	testl	%eax, %eax
               	sete	%al
               	movzbq	%al, %rax
               	shll	$0x4, %eax
               	orl	%eax, %ecx
               	movl	%ecx, -0x128(%rbp)
               	movq	<rip>, %rdi # <addr>
               	leaq	-0x128(%rbp), %rsi
               	movl	$0x4, %edx
               	callq	<addr>
               	movq	%rax, <rip> # <addr>
               	movl	$0x3d, %edi
               	callq	<addr>
               	vmovups	-0x150(%rbp), %ymm14
               	vmovups	-0x190(%rbp), %ymm15
               	vcmpeq_usps	%ymm15, %ymm14, %ymm0
               	vmovups	%ymm0, (%rsp)
               	movq	<rip>, %rdi # <addr>
               	leaq	(%rsp), %rsi
               	movl	$0x20, %edx
               	vzeroupper
               	callq	<addr>
               	movq	%rax, <rip> # <addr>
               	vmovups	-0x170(%rbp), %ymm14
               	vmovups	-0x1b0(%rbp), %ymm15
               	vcmpeq_uspd	%ymm15, %ymm14, %ymm0
               	vmovups	%ymm0, (%rsp)
               	movq	<rip>, %rdi # <addr>
               	leaq	(%rsp), %rsi
               	movl	$0x20, %edx
               	vzeroupper
               	callq	<addr>
               	movq	%rax, <rip> # <addr>
               	vmovdqu	-0x150(%rbp), %xmm0
               	vmovdqu	-0x190(%rbp), %xmm1
               	vcmpeq_usss	%xmm1, %xmm0, %xmm0
               	vmovups	%xmm0, (%rsp)
               	movq	<rip>, %rdi # <addr>
               	leaq	(%rsp), %rsi
               	movl	$0x10, %edx
               	vzeroupper
               	callq	<addr>
               	movq	%rax, <rip> # <addr>
               	vmovdqu	-0x170(%rbp), %xmm0
               	vmovdqu	-0x1b0(%rbp), %xmm1
               	vcmpeq_ussd	%xmm1, %xmm0, %xmm0
               	vmovups	%xmm0, (%rsp)
               	movq	<rip>, %rdi # <addr>
               	leaq	(%rsp), %rsi
               	movl	$0x10, %edx
               	vzeroupper
               	callq	<addr>
               	movq	%rax, <rip> # <addr>
               	movl	$0x3d, %edi
               	callq	<addr>
               	movl	%eax, %ecx
               	andl	$0x1, %ecx
               	testl	%ecx, %ecx
               	sete	%cl
               	movzbq	%cl, %rcx
               	testl	%ecx, %ecx
               	sete	%cl
               	movzbq	%cl, %rcx
               	movl	%eax, %edx
               	andl	$0x4, %edx
               	testl	%edx, %edx
               	sete	%dl
               	movzbq	%dl, %rdx
               	testl	%edx, %edx
               	sete	%dl
               	movzbq	%dl, %rdx
               	shll	%edx
               	orl	%edx, %ecx
               	movl	%eax, %edx
               	andl	$0x8, %edx
               	testl	%edx, %edx
               	sete	%dl
               	movzbq	%dl, %rdx
               	testl	%edx, %edx
               	sete	%dl
               	movzbq	%dl, %rdx
               	shll	$0x2, %edx
               	orl	%edx, %ecx
               	movl	%eax, %edx
               	andl	$0x10, %edx
               	testl	%edx, %edx
               	sete	%dl
               	movzbq	%dl, %rdx
               	testl	%edx, %edx
               	sete	%dl
               	movzbq	%dl, %rdx
               	shll	$0x3, %edx
               	orl	%edx, %ecx
               	andl	$0x20, %eax
               	testl	%eax, %eax
               	sete	%al
               	movzbq	%al, %rax
               	testl	%eax, %eax
               	sete	%al
               	movzbq	%al, %rax
               	shll	$0x4, %eax
               	orl	%eax, %ecx
               	movl	%ecx, -0x128(%rbp)
               	movq	<rip>, %rdi # <addr>
               	leaq	-0x128(%rbp), %rsi
               	movl	$0x4, %edx
               	callq	<addr>
               	movq	%rax, <rip> # <addr>
               	movl	$0x3d, %edi
               	callq	<addr>
               	vmovups	-0x150(%rbp), %ymm14
               	vmovups	-0x190(%rbp), %ymm15
               	vcmpnge_uqps	%ymm15, %ymm14, %ymm0
               	vmovups	%ymm0, (%rsp)
               	movq	<rip>, %rdi # <addr>
               	leaq	(%rsp), %rsi
               	movl	$0x20, %edx
               	vzeroupper
               	callq	<addr>
               	movq	%rax, <rip> # <addr>
               	vmovups	-0x170(%rbp), %ymm14
               	vmovups	-0x1b0(%rbp), %ymm15
               	vcmpnge_uqpd	%ymm15, %ymm14, %ymm0
               	vmovups	%ymm0, (%rsp)
               	movq	<rip>, %rdi # <addr>
               	leaq	(%rsp), %rsi
               	movl	$0x20, %edx
               	vzeroupper
               	callq	<addr>
               	movq	%rax, <rip> # <addr>
               	vmovdqu	-0x150(%rbp), %xmm0
               	vmovdqu	-0x190(%rbp), %xmm1
               	vcmpnge_uqss	%xmm1, %xmm0, %xmm0
               	vmovups	%xmm0, (%rsp)
               	movq	<rip>, %rdi # <addr>
               	leaq	(%rsp), %rsi
               	movl	$0x10, %edx
               	vzeroupper
               	callq	<addr>
               	movq	%rax, <rip> # <addr>
               	vmovdqu	-0x170(%rbp), %xmm0
               	vmovdqu	-0x1b0(%rbp), %xmm1
               	vcmpnge_uqsd	%xmm1, %xmm0, %xmm0
               	vmovups	%xmm0, (%rsp)
               	movq	<rip>, %rdi # <addr>
               	leaq	(%rsp), %rsi
               	movl	$0x10, %edx
               	vzeroupper
               	callq	<addr>
               	movq	%rax, <rip> # <addr>
               	movl	$0x3d, %edi
               	callq	<addr>
               	movl	%eax, %ecx
               	andl	$0x1, %ecx
               	testl	%ecx, %ecx
               	sete	%cl
               	movzbq	%cl, %rcx
               	testl	%ecx, %ecx
               	sete	%cl
               	movzbq	%cl, %rcx
               	movl	%eax, %edx
               	andl	$0x4, %edx
               	testl	%edx, %edx
               	sete	%dl
               	movzbq	%dl, %rdx
               	testl	%edx, %edx
               	sete	%dl
               	movzbq	%dl, %rdx
               	shll	%edx
               	orl	%edx, %ecx
               	movl	%eax, %edx
               	andl	$0x8, %edx
               	testl	%edx, %edx
               	sete	%dl
               	movzbq	%dl, %rdx
               	testl	%edx, %edx
               	sete	%dl
               	movzbq	%dl, %rdx
               	shll	$0x2, %edx
               	orl	%edx, %ecx
               	movl	%eax, %edx
               	andl	$0x10, %edx
               	testl	%edx, %edx
               	sete	%dl
               	movzbq	%dl, %rdx
               	testl	%edx, %edx
               	sete	%dl
               	movzbq	%dl, %rdx
               	shll	$0x3, %edx
               	orl	%edx, %ecx
               	andl	$0x20, %eax
               	testl	%eax, %eax
               	sete	%al
               	movzbq	%al, %rax
               	testl	%eax, %eax
               	sete	%al
               	movzbq	%al, %rax
               	shll	$0x4, %eax
               	orl	%eax, %ecx
               	movl	%ecx, -0x128(%rbp)
               	movq	<rip>, %rdi # <addr>
               	leaq	-0x128(%rbp), %rsi
               	movl	$0x4, %edx
               	callq	<addr>
               	movq	%rax, <rip> # <addr>
               	movl	$0x3d, %edi
               	callq	<addr>
               	vmovups	-0x150(%rbp), %ymm14
               	vmovups	-0x190(%rbp), %ymm15
               	vcmpngt_uqps	%ymm15, %ymm14, %ymm0
               	vmovups	%ymm0, (%rsp)
               	movq	<rip>, %rdi # <addr>
               	leaq	(%rsp), %rsi
               	movl	$0x20, %edx
               	vzeroupper
               	callq	<addr>
               	movq	%rax, <rip> # <addr>
               	vmovups	-0x170(%rbp), %ymm14
               	vmovups	-0x1b0(%rbp), %ymm15
               	vcmpngt_uqpd	%ymm15, %ymm14, %ymm0
               	vmovups	%ymm0, (%rsp)
               	movq	<rip>, %rdi # <addr>
               	leaq	(%rsp), %rsi
               	movl	$0x20, %edx
               	vzeroupper
               	callq	<addr>
               	movq	%rax, <rip> # <addr>
               	vmovdqu	-0x150(%rbp), %xmm0
               	vmovdqu	-0x190(%rbp), %xmm1
               	vcmpngt_uqss	%xmm1, %xmm0, %xmm0
               	vmovups	%xmm0, (%rsp)
               	movq	<rip>, %rdi # <addr>
               	leaq	(%rsp), %rsi
               	movl	$0x10, %edx
               	vzeroupper
               	callq	<addr>
               	movq	%rax, <rip> # <addr>
               	vmovdqu	-0x170(%rbp), %xmm0
               	vmovdqu	-0x1b0(%rbp), %xmm1
               	vcmpngt_uqsd	%xmm1, %xmm0, %xmm0
               	vmovups	%xmm0, (%rsp)
               	movq	<rip>, %rdi # <addr>
               	leaq	(%rsp), %rsi
               	movl	$0x10, %edx
               	vzeroupper
               	callq	<addr>
               	movq	%rax, <rip> # <addr>
               	movl	$0x3d, %edi
               	callq	<addr>
               	movl	%eax, %ecx
               	andl	$0x1, %ecx
               	testl	%ecx, %ecx
               	sete	%cl
               	movzbq	%cl, %rcx
               	testl	%ecx, %ecx
               	sete	%cl
               	movzbq	%cl, %rcx
               	movl	%eax, %edx
               	andl	$0x4, %edx
               	testl	%edx, %edx
               	sete	%dl
               	movzbq	%dl, %rdx
               	testl	%edx, %edx
               	sete	%dl
               	movzbq	%dl, %rdx
               	shll	%edx
               	orl	%edx, %ecx
               	movl	%eax, %edx
               	andl	$0x8, %edx
               	testl	%edx, %edx
               	sete	%dl
               	movzbq	%dl, %rdx
               	testl	%edx, %edx
               	sete	%dl
               	movzbq	%dl, %rdx
               	shll	$0x2, %edx
               	orl	%edx, %ecx
               	movl	%eax, %edx
               	andl	$0x10, %edx
               	testl	%edx, %edx
               	sete	%dl
               	movzbq	%dl, %rdx
               	testl	%edx, %edx
               	sete	%dl
               	movzbq	%dl, %rdx
               	shll	$0x3, %edx
               	orl	%edx, %ecx
               	andl	$0x20, %eax
               	testl	%eax, %eax
               	sete	%al
               	movzbq	%al, %rax
               	testl	%eax, %eax
               	sete	%al
               	movzbq	%al, %rax
               	shll	$0x4, %eax
               	orl	%eax, %ecx
               	movl	%ecx, -0x128(%rbp)
               	movq	<rip>, %rdi # <addr>
               	leaq	-0x128(%rbp), %rsi
               	movl	$0x4, %edx
               	callq	<addr>
               	movq	%rax, <rip> # <addr>
               	movl	$0x3d, %edi
               	callq	<addr>
               	vmovups	-0x150(%rbp), %ymm14
               	vmovups	-0x190(%rbp), %ymm15
               	vcmpfalse_osps	%ymm15, %ymm14, %ymm0
               	vmovups	%ymm0, (%rsp)
               	movq	<rip>, %rdi # <addr>
               	leaq	(%rsp), %rsi
               	movl	$0x20, %edx
               	vzeroupper
               	callq	<addr>
               	movq	%rax, <rip> # <addr>
               	vmovups	-0x170(%rbp), %ymm14
               	vmovups	-0x1b0(%rbp), %ymm15
               	vcmpfalse_ospd	%ymm15, %ymm14, %ymm0
               	vmovups	%ymm0, (%rsp)
               	movq	<rip>, %rdi # <addr>
               	leaq	(%rsp), %rsi
               	movl	$0x20, %edx
               	vzeroupper
               	callq	<addr>
               	movq	%rax, <rip> # <addr>
               	vmovdqu	-0x150(%rbp), %xmm0
               	vmovdqu	-0x190(%rbp), %xmm1
               	vcmpfalse_osss	%xmm1, %xmm0, %xmm0
               	vmovups	%xmm0, (%rsp)
               	movq	<rip>, %rdi # <addr>
               	leaq	(%rsp), %rsi
               	movl	$0x10, %edx
               	vzeroupper
               	callq	<addr>
               	movq	%rax, <rip> # <addr>
               	vmovdqu	-0x170(%rbp), %xmm0
               	vmovdqu	-0x1b0(%rbp), %xmm1
               	vcmpfalse_ossd	%xmm1, %xmm0, %xmm0
               	vmovups	%xmm0, (%rsp)
               	movq	<rip>, %rdi # <addr>
               	leaq	(%rsp), %rsi
               	movl	$0x10, %edx
               	vzeroupper
               	callq	<addr>
               	movq	%rax, <rip> # <addr>
               	movl	$0x3d, %edi
               	callq	<addr>
               	movl	%eax, %ecx
               	andl	$0x1, %ecx
               	testl	%ecx, %ecx
               	sete	%cl
               	movzbq	%cl, %rcx
               	testl	%ecx, %ecx
               	sete	%cl
               	movzbq	%cl, %rcx
               	movl	%eax, %edx
               	andl	$0x4, %edx
               	testl	%edx, %edx
               	sete	%dl
               	movzbq	%dl, %rdx
               	testl	%edx, %edx
               	sete	%dl
               	movzbq	%dl, %rdx
               	shll	%edx
               	orl	%edx, %ecx
               	movl	%eax, %edx
               	andl	$0x8, %edx
               	testl	%edx, %edx
               	sete	%dl
               	movzbq	%dl, %rdx
               	testl	%edx, %edx
               	sete	%dl
               	movzbq	%dl, %rdx
               	shll	$0x2, %edx
               	orl	%edx, %ecx
               	movl	%eax, %edx
               	andl	$0x10, %edx
               	testl	%edx, %edx
               	sete	%dl
               	movzbq	%dl, %rdx
               	testl	%edx, %edx
               	sete	%dl
               	movzbq	%dl, %rdx
               	shll	$0x3, %edx
               	orl	%edx, %ecx
               	andl	$0x20, %eax
               	testl	%eax, %eax
               	sete	%al
               	movzbq	%al, %rax
               	testl	%eax, %eax
               	sete	%al
               	movzbq	%al, %rax
               	shll	$0x4, %eax
               	orl	%eax, %ecx
               	movl	%ecx, -0x128(%rbp)
               	movq	<rip>, %rdi # <addr>
               	leaq	-0x128(%rbp), %rsi
               	movl	$0x4, %edx
               	callq	<addr>
               	movq	%rax, <rip> # <addr>
               	movl	$0x3d, %edi
               	callq	<addr>
               	vmovups	-0x150(%rbp), %ymm14
               	vmovups	-0x190(%rbp), %ymm15
               	vcmpneq_osps	%ymm15, %ymm14, %ymm0
               	vmovups	%ymm0, (%rsp)
               	movq	<rip>, %rdi # <addr>
               	leaq	(%rsp), %rsi
               	movl	$0x20, %edx
               	vzeroupper
               	callq	<addr>
               	movq	%rax, <rip> # <addr>
               	vmovups	-0x170(%rbp), %ymm14
               	vmovups	-0x1b0(%rbp), %ymm15
               	vcmpneq_ospd	%ymm15, %ymm14, %ymm0
               	vmovups	%ymm0, (%rsp)
               	movq	<rip>, %rdi # <addr>
               	leaq	(%rsp), %rsi
               	movl	$0x20, %edx
               	vzeroupper
               	callq	<addr>
               	movq	%rax, <rip> # <addr>
               	vmovdqu	-0x150(%rbp), %xmm0
               	vmovdqu	-0x190(%rbp), %xmm1
               	vcmpneq_osss	%xmm1, %xmm0, %xmm0
               	vmovups	%xmm0, (%rsp)
               	movq	<rip>, %rdi # <addr>
               	leaq	(%rsp), %rsi
               	movl	$0x10, %edx
               	vzeroupper
               	callq	<addr>
               	movq	%rax, <rip> # <addr>
               	vmovdqu	-0x170(%rbp), %xmm0
               	vmovdqu	-0x1b0(%rbp), %xmm1
               	vcmpneq_ossd	%xmm1, %xmm0, %xmm0
               	vmovups	%xmm0, (%rsp)
               	movq	<rip>, %rdi # <addr>
               	leaq	(%rsp), %rsi
               	movl	$0x10, %edx
               	vzeroupper
               	callq	<addr>
               	movq	%rax, <rip> # <addr>
               	movl	$0x3d, %edi
               	callq	<addr>
               	movl	%eax, %ecx
               	andl	$0x1, %ecx
               	testl	%ecx, %ecx
               	sete	%cl
               	movzbq	%cl, %rcx
               	testl	%ecx, %ecx
               	sete	%cl
               	movzbq	%cl, %rcx
               	movl	%eax, %edx
               	andl	$0x4, %edx
               	testl	%edx, %edx
               	sete	%dl
               	movzbq	%dl, %rdx
               	testl	%edx, %edx
               	sete	%dl
               	movzbq	%dl, %rdx
               	shll	%edx
               	orl	%edx, %ecx
               	movl	%eax, %edx
               	andl	$0x8, %edx
               	testl	%edx, %edx
               	sete	%dl
               	movzbq	%dl, %rdx
               	testl	%edx, %edx
               	sete	%dl
               	movzbq	%dl, %rdx
               	shll	$0x2, %edx
               	orl	%edx, %ecx
               	movl	%eax, %edx
               	andl	$0x10, %edx
               	testl	%edx, %edx
               	sete	%dl
               	movzbq	%dl, %rdx
               	testl	%edx, %edx
               	sete	%dl
               	movzbq	%dl, %rdx
               	shll	$0x3, %edx
               	orl	%edx, %ecx
               	andl	$0x20, %eax
               	testl	%eax, %eax
               	sete	%al
               	movzbq	%al, %rax
               	testl	%eax, %eax
               	sete	%al
               	movzbq	%al, %rax
               	shll	$0x4, %eax
               	orl	%eax, %ecx
               	movl	%ecx, -0x128(%rbp)
               	movq	<rip>, %rdi # <addr>
               	leaq	-0x128(%rbp), %rsi
               	movl	$0x4, %edx
               	callq	<addr>
               	movq	%rax, <rip> # <addr>
               	movl	$0x3d, %edi
               	callq	<addr>
               	vmovups	-0x150(%rbp), %ymm14
               	vmovups	-0x190(%rbp), %ymm15
               	vcmpge_oqps	%ymm15, %ymm14, %ymm0
               	vmovups	%ymm0, (%rsp)
               	movq	<rip>, %rdi # <addr>
               	leaq	(%rsp), %rsi
               	movl	$0x20, %edx
               	vzeroupper
               	callq	<addr>
               	movq	%rax, <rip> # <addr>
               	vmovups	-0x170(%rbp), %ymm14
               	vmovups	-0x1b0(%rbp), %ymm15
               	vcmpge_oqpd	%ymm15, %ymm14, %ymm0
               	vmovups	%ymm0, (%rsp)
               	movq	<rip>, %rdi # <addr>
               	leaq	(%rsp), %rsi
               	movl	$0x20, %edx
               	vzeroupper
               	callq	<addr>
               	movq	%rax, <rip> # <addr>
               	vmovdqu	-0x150(%rbp), %xmm0
               	vmovdqu	-0x190(%rbp), %xmm1
               	vcmpge_oqss	%xmm1, %xmm0, %xmm0
               	vmovups	%xmm0, (%rsp)
               	movq	<rip>, %rdi # <addr>
               	leaq	(%rsp), %rsi
               	movl	$0x10, %edx
               	vzeroupper
               	callq	<addr>
               	movq	%rax, <rip> # <addr>
               	vmovdqu	-0x170(%rbp), %xmm0
               	vmovdqu	-0x1b0(%rbp), %xmm1
               	vcmpge_oqsd	%xmm1, %xmm0, %xmm0
               	vmovups	%xmm0, (%rsp)
               	movq	<rip>, %rdi # <addr>
               	leaq	(%rsp), %rsi
               	movl	$0x10, %edx
               	vzeroupper
               	callq	<addr>
               	movq	%rax, <rip> # <addr>
               	movl	$0x3d, %edi
               	callq	<addr>
               	movl	%eax, %ecx
               	andl	$0x1, %ecx
               	testl	%ecx, %ecx
               	sete	%cl
               	movzbq	%cl, %rcx
               	testl	%ecx, %ecx
               	sete	%cl
               	movzbq	%cl, %rcx
               	movl	%eax, %edx
               	andl	$0x4, %edx
               	testl	%edx, %edx
               	sete	%dl
               	movzbq	%dl, %rdx
               	testl	%edx, %edx
               	sete	%dl
               	movzbq	%dl, %rdx
               	shll	%edx
               	orl	%edx, %ecx
               	movl	%eax, %edx
               	andl	$0x8, %edx
               	testl	%edx, %edx
               	sete	%dl
               	movzbq	%dl, %rdx
               	testl	%edx, %edx
               	sete	%dl
               	movzbq	%dl, %rdx
               	shll	$0x2, %edx
               	orl	%edx, %ecx
               	movl	%eax, %edx
               	andl	$0x10, %edx
               	testl	%edx, %edx
               	sete	%dl
               	movzbq	%dl, %rdx
               	testl	%edx, %edx
               	sete	%dl
               	movzbq	%dl, %rdx
               	shll	$0x3, %edx
               	orl	%edx, %ecx
               	andl	$0x20, %eax
               	testl	%eax, %eax
               	sete	%al
               	movzbq	%al, %rax
               	testl	%eax, %eax
               	sete	%al
               	movzbq	%al, %rax
               	shll	$0x4, %eax
               	orl	%eax, %ecx
               	movl	%ecx, -0x128(%rbp)
               	movq	<rip>, %rdi # <addr>
               	leaq	-0x128(%rbp), %rsi
               	movl	$0x4, %edx
               	callq	<addr>
               	movq	%rax, <rip> # <addr>
               	movl	$0x3d, %edi
               	callq	<addr>
               	vmovups	-0x150(%rbp), %ymm14
               	vmovups	-0x190(%rbp), %ymm15
               	vcmpgt_oqps	%ymm15, %ymm14, %ymm0
               	vmovups	%ymm0, (%rsp)
               	movq	<rip>, %rdi # <addr>
               	leaq	(%rsp), %rsi
               	movl	$0x20, %edx
               	vzeroupper
               	callq	<addr>
               	movq	%rax, <rip> # <addr>
               	vmovups	-0x170(%rbp), %ymm14
               	vmovups	-0x1b0(%rbp), %ymm15
               	vcmpgt_oqpd	%ymm15, %ymm14, %ymm0
               	vmovups	%ymm0, (%rsp)
               	movq	<rip>, %rdi # <addr>
               	leaq	(%rsp), %rsi
               	movl	$0x20, %edx
               	vzeroupper
               	callq	<addr>
               	movq	%rax, <rip> # <addr>
               	vmovdqu	-0x150(%rbp), %xmm0
               	vmovdqu	-0x190(%rbp), %xmm1
               	vcmpgt_oqss	%xmm1, %xmm0, %xmm0
               	vmovups	%xmm0, (%rsp)
               	movq	<rip>, %rdi # <addr>
               	leaq	(%rsp), %rsi
               	movl	$0x10, %edx
               	vzeroupper
               	callq	<addr>
               	movq	%rax, <rip> # <addr>
               	vmovdqu	-0x170(%rbp), %xmm0
               	vmovdqu	-0x1b0(%rbp), %xmm1
               	vcmpgt_oqsd	%xmm1, %xmm0, %xmm0
               	vmovups	%xmm0, (%rsp)
               	movq	<rip>, %rdi # <addr>
               	leaq	(%rsp), %rsi
               	movl	$0x10, %edx
               	vzeroupper
               	callq	<addr>
               	movq	%rax, <rip> # <addr>
               	movl	$0x3d, %edi
               	callq	<addr>
               	movl	%eax, %ecx
               	andl	$0x1, %ecx
               	testl	%ecx, %ecx
               	sete	%cl
               	movzbq	%cl, %rcx
               	testl	%ecx, %ecx
               	sete	%cl
               	movzbq	%cl, %rcx
               	movl	%eax, %edx
               	andl	$0x4, %edx
               	testl	%edx, %edx
               	sete	%dl
               	movzbq	%dl, %rdx
               	testl	%edx, %edx
               	sete	%dl
               	movzbq	%dl, %rdx
               	shll	%edx
               	orl	%edx, %ecx
               	movl	%eax, %edx
               	andl	$0x8, %edx
               	testl	%edx, %edx
               	sete	%dl
               	movzbq	%dl, %rdx
               	testl	%edx, %edx
               	sete	%dl
               	movzbq	%dl, %rdx
               	shll	$0x2, %edx
               	orl	%edx, %ecx
               	movl	%eax, %edx
               	andl	$0x10, %edx
               	testl	%edx, %edx
               	sete	%dl
               	movzbq	%dl, %rdx
               	testl	%edx, %edx
               	sete	%dl
               	movzbq	%dl, %rdx
               	shll	$0x3, %edx
               	orl	%edx, %ecx
               	andl	$0x20, %eax
               	testl	%eax, %eax
               	sete	%al
               	movzbq	%al, %rax
               	testl	%eax, %eax
               	sete	%al
               	movzbq	%al, %rax
               	shll	$0x4, %eax
               	orl	%eax, %ecx
               	movl	%ecx, -0x128(%rbp)
               	movq	<rip>, %rdi # <addr>
               	leaq	-0x128(%rbp), %rsi
               	movl	$0x4, %edx
               	callq	<addr>
               	movq	%rax, <rip> # <addr>
               	movl	$0x3d, %edi
               	callq	<addr>
               	vmovups	-0x150(%rbp), %ymm14
               	vmovups	-0x190(%rbp), %ymm15
               	vcmptrue_usps	%ymm15, %ymm14, %ymm0
               	vmovups	%ymm0, (%rsp)
               	movq	<rip>, %rdi # <addr>
               	leaq	(%rsp), %rsi
               	movl	$0x20, %edx
               	vzeroupper
               	callq	<addr>
               	movq	%rax, <rip> # <addr>
               	vmovups	-0x170(%rbp), %ymm14
               	vmovups	-0x1b0(%rbp), %ymm15
               	vcmptrue_uspd	%ymm15, %ymm14, %ymm0
               	vmovups	%ymm0, (%rsp)
               	movq	<rip>, %rdi # <addr>
               	leaq	(%rsp), %rsi
               	movl	$0x20, %edx
               	vzeroupper
               	callq	<addr>
               	movq	%rax, <rip> # <addr>
               	vmovdqu	-0x150(%rbp), %xmm0
               	vmovdqu	-0x190(%rbp), %xmm1
               	vcmptrue_usss	%xmm1, %xmm0, %xmm0
               	vmovups	%xmm0, (%rsp)
               	movq	<rip>, %rdi # <addr>
               	leaq	(%rsp), %rsi
               	movl	$0x10, %edx
               	vzeroupper
               	callq	<addr>
               	movq	%rax, <rip> # <addr>
               	vmovdqu	-0x170(%rbp), %xmm0
               	vmovdqu	-0x1b0(%rbp), %xmm1
               	vcmptrue_ussd	%xmm1, %xmm0, %xmm0
               	vmovups	%xmm0, (%rsp)
               	movq	<rip>, %rdi # <addr>
               	leaq	(%rsp), %rsi
               	movl	$0x10, %edx
               	vzeroupper
               	callq	<addr>
               	movq	%rax, <rip> # <addr>
               	movl	$0x3d, %edi
               	callq	<addr>
               	movl	%eax, %ecx
               	andl	$0x1, %ecx
               	testl	%ecx, %ecx
               	sete	%cl
               	movzbq	%cl, %rcx
               	testl	%ecx, %ecx
               	sete	%cl
               	movzbq	%cl, %rcx
               	movl	%eax, %edx
               	andl	$0x4, %edx
               	testl	%edx, %edx
               	sete	%dl
               	movzbq	%dl, %rdx
               	testl	%edx, %edx
               	sete	%dl
               	movzbq	%dl, %rdx
               	shll	%edx
               	orl	%edx, %ecx
               	movl	%eax, %edx
               	andl	$0x8, %edx
               	testl	%edx, %edx
               	sete	%dl
               	movzbq	%dl, %rdx
               	testl	%edx, %edx
               	sete	%dl
               	movzbq	%dl, %rdx
               	shll	$0x2, %edx
               	orl	%edx, %ecx
               	movl	%eax, %edx
               	andl	$0x10, %edx
               	testl	%edx, %edx
               	sete	%dl
               	movzbq	%dl, %rdx
               	testl	%edx, %edx
               	sete	%dl
               	movzbq	%dl, %rdx
               	shll	$0x3, %edx
               	orl	%edx, %ecx
               	andl	$0x20, %eax
               	testl	%eax, %eax
               	sete	%al
               	movzbq	%al, %rax
               	testl	%eax, %eax
               	sete	%al
               	movzbq	%al, %rax
               	shll	$0x4, %eax
               	orl	%eax, %ecx
               	movl	%ecx, -0x128(%rbp)
               	movq	<rip>, %rdi # <addr>
               	leaq	-0x128(%rbp), %rsi
               	movl	$0x4, %edx
               	callq	<addr>
               	movq	%rax, <rip> # <addr>
               	movl	$0x3d, %edi
               	callq	<addr>
               	movl	$0x3d, %edi
               	callq	<addr>
               	vmovups	-0x150(%rbp), %ymm0
               	vextracti128	$0x1, %ymm0, %xmm1
               	vcvtps2dq	%xmm1, %xmm1
               	vcvtps2dq	%xmm0, %xmm0
               	vmovdqa	%xmm0, %xmm0
               	vinserti128	$0x1, %xmm1, %ymm0, %ymm0
               	vmovups	%ymm0, (%rsp)
               	movq	<rip>, %rdi # <addr>
               	leaq	(%rsp), %rsi
               	movl	$0x20, %edx
               	vzeroupper
               	callq	<addr>
               	movq	%rax, <rip> # <addr>
               	vmovups	-0x150(%rbp), %ymm0
               	vextracti128	$0x1, %ymm0, %xmm1
               	vcvttps2dq	%xmm1, %xmm1
               	vcvttps2dq	%xmm0, %xmm0
               	vmovdqa	%xmm0, %xmm0
               	vinserti128	$0x1, %xmm1, %ymm0, %ymm0
               	vmovups	%ymm0, (%rsp)
               	movq	<rip>, %rdi # <addr>
               	leaq	(%rsp), %rsi
               	movl	$0x20, %edx
               	vzeroupper
               	callq	<addr>
               	movq	%rax, <rip> # <addr>
               	vmovups	-0x190(%rbp), %ymm14
               	vcvtdq2ps	%ymm14, %ymm0
               	vmovups	%ymm0, (%rsp)
               	movq	<rip>, %rdi # <addr>
               	leaq	(%rsp), %rsi
               	movl	$0x20, %edx
               	vzeroupper
               	callq	<addr>
               	movq	%rax, <rip> # <addr>
               	vmovups	-0x170(%rbp), %ymm0
               	vmovdqa	%xmm0, %xmm1
               	vcvtpd2ps	%xmm1, %xmm1
               	vextracti128	$0x1, %ymm0, %xmm0
               	vcvtpd2ps	%xmm0, %xmm0
               	vmovd	%xmm1, %eax
               	movslq	%eax, %rax
               	vmovd	%eax, %xmm2
               	vpextrd	$0x1, %xmm1, %eax
               	movslq	%eax, %rax
               	vmovaps	%xmm2, %xmm1
               	vpinsrd	$0x1, %eax, %xmm1, %xmm1
               	vmovd	%xmm0, %eax
               	movslq	%eax, %rax
               	vpinsrd	$0x2, %eax, %xmm1, %xmm1
               	vpextrd	$0x1, %xmm0, %eax
               	movslq	%eax, %rax
               	vmovaps	%xmm1, %xmm0
               	vpinsrd	$0x3, %eax, %xmm0, %xmm0
               	vmovups	%xmm0, 0xa0(%rsp)
               	movq	<rip>, %rdi # <addr>
               	leaq	0xa0(%rsp), %rsi
               	movl	$0x10, %edx
               	vzeroupper
               	callq	<addr>
               	movq	%rax, <rip> # <addr>
               	vmovdqu	-0x150(%rbp), %xmm0
               	vcvtps2pd	%xmm0, %xmm1
               	vpextrd	$0x2, %xmm0, %eax
               	movslq	%eax, %rax
               	vmovd	%eax, %xmm2
               	vpextrd	$0x3, %xmm0, %eax
               	movslq	%eax, %rax
               	vpinsrd	$0x1, %eax, %xmm2, %xmm2
               	vpextrd	$0x2, %xmm0, %eax
               	movslq	%eax, %rax
               	vpinsrd	$0x2, %eax, %xmm2, %xmm2
               	vpextrd	$0x3, %xmm0, %eax
               	movslq	%eax, %rax
               	vmovaps	%xmm2, %xmm0
               	vpinsrd	$0x3, %eax, %xmm0, %xmm0
               	vcvtps2pd	%xmm0, %xmm0
               	vmovdqa	%xmm1, %xmm1
               	vinserti128	$0x1, %xmm0, %ymm1, %ymm0
               	vmovups	%ymm0, 0x20(%rsp)
               	movq	<rip>, %rdi # <addr>
               	leaq	0x20(%rsp), %rsi
               	movl	$0x20, %edx
               	vzeroupper
               	callq	<addr>
               	movq	%rax, <rip> # <addr>
               	vmovups	-0x170(%rbp), %ymm0
               	vmovdqa	%xmm0, %xmm1
               	vcvtpd2dq	%xmm1, %xmm1
               	vextracti128	$0x1, %ymm0, %xmm0
               	vcvtpd2dq	%xmm0, %xmm0
               	vpunpcklqdq	%xmm0, %xmm1, %xmm0 # xmm0 = xmm1[0],xmm0[0]
               	vmovups	%xmm0, 0xb0(%rsp)
               	movq	<rip>, %rdi # <addr>
               	leaq	0xb0(%rsp), %rsi
               	movl	$0x10, %edx
               	vzeroupper
               	callq	<addr>
               	movq	%rax, <rip> # <addr>
               	vmovups	-0x170(%rbp), %ymm0
               	vmovdqa	%xmm0, %xmm1
               	vcvttpd2dq	%xmm1, %xmm1
               	vextracti128	$0x1, %ymm0, %xmm0
               	vcvttpd2dq	%xmm0, %xmm0
               	vpunpcklqdq	%xmm0, %xmm1, %xmm0 # xmm0 = xmm1[0],xmm0[0]
               	vmovups	%xmm0, (%rsp)
               	movq	<rip>, %rdi # <addr>
               	leaq	(%rsp), %rsi
               	movl	$0x10, %edx
               	vzeroupper
               	callq	<addr>
               	movq	%rax, <rip> # <addr>
               	vmovdqu	-0x1b0(%rbp), %xmm0
               	vcvtdq2pd	%xmm0, %ymm0
               	vmovups	%ymm0, (%rsp)
               	movq	<rip>, %rdi # <addr>
               	leaq	(%rsp), %rsi
               	movl	$0x20, %edx
               	vzeroupper
               	callq	<addr>
               	movq	%rax, <rip> # <addr>
               	movl	$0x3d, %edi
               	callq	<addr>
               	movl	%eax, %ecx
               	andl	$0x1, %ecx
               	testl	%ecx, %ecx
               	sete	%cl
               	movzbq	%cl, %rcx
               	testl	%ecx, %ecx
               	sete	%cl
               	movzbq	%cl, %rcx
               	movl	%eax, %edx
               	andl	$0x4, %edx
               	testl	%edx, %edx
               	sete	%dl
               	movzbq	%dl, %rdx
               	testl	%edx, %edx
               	sete	%dl
               	movzbq	%dl, %rdx
               	shll	%edx
               	orl	%edx, %ecx
               	movl	%eax, %edx
               	andl	$0x8, %edx
               	testl	%edx, %edx
               	sete	%dl
               	movzbq	%dl, %rdx
               	testl	%edx, %edx
               	sete	%dl
               	movzbq	%dl, %rdx
               	shll	$0x2, %edx
               	orl	%edx, %ecx
               	movl	%eax, %edx
               	andl	$0x10, %edx
               	testl	%edx, %edx
               	sete	%dl
               	movzbq	%dl, %rdx
               	testl	%edx, %edx
               	sete	%dl
               	movzbq	%dl, %rdx
               	shll	$0x3, %edx
               	orl	%edx, %ecx
               	andl	$0x20, %eax
               	testl	%eax, %eax
               	sete	%al
               	movzbq	%al, %rax
               	testl	%eax, %eax
               	sete	%al
               	movzbq	%al, %rax
               	shll	$0x4, %eax
               	orl	%eax, %ecx
               	movl	%ecx, -0x128(%rbp)
               	movq	<rip>, %rdi # <addr>
               	leaq	-0x128(%rbp), %rsi
               	movl	$0x4, %edx
               	callq	<addr>
               	movq	%rax, <rip> # <addr>
               	vmovups	-0x150(%rbp), %ymm0
               	vmovdqa	%xmm0, %xmm2
               	vmovups	-0x190(%rbp), %ymm1
               	vmovdqa	%xmm1, %xmm3
               	vandps	%xmm3, %xmm2, %xmm2
               	vextracti128	$0x1, %ymm0, %xmm0
               	vextracti128	$0x1, %ymm1, %xmm1
               	vandps	%xmm1, %xmm0, %xmm0
               	vmovdqa	%xmm2, %xmm1
               	vinserti128	$0x1, %xmm0, %ymm1, %ymm0
               	vmovups	%ymm0, 0x40(%rsp)
               	movq	<rip>, %rdi # <addr>
               	leaq	0x40(%rsp), %rsi
               	movl	$0x20, %edx
               	vzeroupper
               	callq	<addr>
               	movq	%rax, <rip> # <addr>
               	vmovups	-0x170(%rbp), %ymm0
               	vmovdqa	%xmm0, %xmm3
               	vmovups	-0x1b0(%rbp), %ymm1
               	vmovdqa	%xmm1, %xmm4
               	vpcmpeqd	%xmm2, %xmm2, %xmm2
               	vpxor	%xmm2, %xmm3, %xmm3
               	vpand	%xmm4, %xmm3, %xmm3
               	vextracti128	$0x1, %ymm0, %xmm0
               	vextracti128	$0x1, %ymm1, %xmm1
               	vpxor	%xmm2, %xmm0, %xmm0
               	vpand	%xmm1, %xmm0, %xmm0
               	vmovdqa	%xmm3, %xmm1
               	vinserti128	$0x1, %xmm0, %ymm1, %ymm0
               	vmovups	%ymm0, (%rsp)
               	movq	<rip>, %rdi # <addr>
               	leaq	(%rsp), %rsi
               	movl	$0x20, %edx
               	vzeroupper
               	callq	<addr>
               	movq	%rax, <rip> # <addr>
               	vmovups	-0x150(%rbp), %ymm0
               	vmovdqa	%xmm0, %xmm2
               	vmovups	-0x190(%rbp), %ymm1
               	vmovdqa	%xmm1, %xmm3
               	vorps	%xmm3, %xmm2, %xmm2
               	vextracti128	$0x1, %ymm0, %xmm0
               	vextracti128	$0x1, %ymm1, %xmm1
               	vorps	%xmm1, %xmm0, %xmm0
               	vmovdqa	%xmm2, %xmm1
               	vinserti128	$0x1, %xmm0, %ymm1, %ymm0
               	vmovups	%ymm0, (%rsp)
               	movq	<rip>, %rdi # <addr>
               	leaq	(%rsp), %rsi
               	movl	$0x20, %edx
               	vzeroupper
               	callq	<addr>
               	movq	%rax, <rip> # <addr>
               	vmovups	-0x170(%rbp), %ymm0
               	vmovdqa	%xmm0, %xmm2
               	vmovups	-0x1b0(%rbp), %ymm1
               	vmovdqa	%xmm1, %xmm3
               	vpxor	%xmm3, %xmm2, %xmm2
               	vextracti128	$0x1, %ymm0, %xmm0
               	vextracti128	$0x1, %ymm1, %xmm1
               	vpxor	%xmm1, %xmm0, %xmm0
               	vmovdqa	%xmm2, %xmm1
               	vinserti128	$0x1, %xmm0, %ymm1, %ymm0
               	vmovups	%ymm0, (%rsp)
               	movq	<rip>, %rdi # <addr>
               	leaq	(%rsp), %rsi
               	movl	$0x20, %edx
               	vzeroupper
               	callq	<addr>
               	movq	%rax, <rip> # <addr>
               	vmovups	-0x150(%rbp), %ymm0
               	vmovdqa	%xmm0, %xmm1
               	vmovups	-0x190(%rbp), %ymm2
               	vmovdqa	%xmm2, %xmm3
               	vmovd	%xmm1, %eax
               	movslq	%eax, %rax
               	vmovd	%eax, %xmm4
               	vmovd	%xmm3, %eax
               	movslq	%eax, %rax
               	vpinsrd	$0x1, %eax, %xmm4, %xmm4
               	vpextrd	$0x1, %xmm1, %eax
               	movslq	%eax, %rax
               	vmovaps	%xmm4, %xmm1
               	vpinsrd	$0x2, %eax, %xmm1, %xmm1
               	vpextrd	$0x1, %xmm3, %eax
               	movslq	%eax, %rax
               	vmovaps	%xmm1, %xmm3
               	vpinsrd	$0x3, %eax, %xmm3, %xmm3
               	vextracti128	$0x1, %ymm0, %xmm0
               	vextracti128	$0x1, %ymm2, %xmm1
               	vmovd	%xmm0, %eax
               	movslq	%eax, %rax
               	vmovd	%eax, %xmm2
               	vmovd	%xmm1, %eax
               	movslq	%eax, %rax
               	vpinsrd	$0x1, %eax, %xmm2, %xmm2
               	vpextrd	$0x1, %xmm0, %eax
               	movslq	%eax, %rax
               	vmovaps	%xmm2, %xmm0
               	vpinsrd	$0x2, %eax, %xmm0, %xmm0
               	vpextrd	$0x1, %xmm1, %eax
               	movslq	%eax, %rax
               	vpinsrd	$0x3, %eax, %xmm0, %xmm0
               	vmovdqa	%xmm3, %xmm1
               	vinserti128	$0x1, %xmm0, %ymm1, %ymm0
               	vmovups	%ymm0, (%rsp)
               	movq	<rip>, %rdi # <addr>
               	leaq	(%rsp), %rsi
               	movl	$0x20, %edx
               	vzeroupper
               	callq	<addr>
               	movq	%rax, <rip> # <addr>
               	vmovups	-0x170(%rbp), %ymm0
               	vmovdqa	%xmm0, %xmm2
               	vmovups	-0x1b0(%rbp), %ymm1
               	vmovdqa	%xmm1, %xmm3
               	vpextrq	$0x1, %xmm2, %rax
               	vmovq	%rax, %xmm2
               	vpextrq	$0x1, %xmm3, %rax
               	vpinsrq	$0x1, %rax, %xmm2, %xmm2
               	vextracti128	$0x1, %ymm0, %xmm0
               	vextracti128	$0x1, %ymm1, %xmm1
               	vpextrq	$0x1, %xmm0, %rax
               	vmovq	%rax, %xmm0
               	vpextrq	$0x1, %xmm1, %rax
               	vpinsrq	$0x1, %rax, %xmm0, %xmm0
               	vmovdqa	%xmm2, %xmm1
               	vinserti128	$0x1, %xmm0, %ymm1, %ymm0
               	vmovups	%ymm0, (%rsp)
               	movq	<rip>, %rdi # <addr>
               	leaq	(%rsp), %rsi
               	movl	$0x20, %edx
               	vzeroupper
               	callq	<addr>
               	movq	%rax, <rip> # <addr>
               	vmovups	-0x150(%rbp), %ymm0
               	vmovdqa	%xmm0, %xmm1
               	vmovups	-0x190(%rbp), %ymm2
               	vmovdqa	%xmm2, %xmm3
               	vmovd	%xmm1, %eax
               	movslq	%eax, %rax
               	vmovd	%eax, %xmm4
               	vpextrd	$0x3, %xmm1, %eax
               	movslq	%eax, %rax
               	vmovaps	%xmm4, %xmm1
               	vpinsrd	$0x1, %eax, %xmm1, %xmm1
               	vpextrd	$0x1, %xmm3, %eax
               	movslq	%eax, %rax
               	vpinsrd	$0x2, %eax, %xmm1, %xmm1
               	vpextrd	$0x2, %xmm3, %eax
               	movslq	%eax, %rax
               	vmovaps	%xmm1, %xmm3
               	vpinsrd	$0x3, %eax, %xmm3, %xmm3
               	vextracti128	$0x1, %ymm0, %xmm0
               	vextracti128	$0x1, %ymm2, %xmm1
               	vmovd	%xmm0, %eax
               	movslq	%eax, %rax
               	vmovd	%eax, %xmm2
               	vpextrd	$0x3, %xmm0, %eax
               	movslq	%eax, %rax
               	vmovaps	%xmm2, %xmm0
               	vpinsrd	$0x1, %eax, %xmm0, %xmm0
               	vpextrd	$0x1, %xmm1, %eax
               	movslq	%eax, %rax
               	vpinsrd	$0x2, %eax, %xmm0, %xmm0
               	vpextrd	$0x2, %xmm1, %eax
               	movslq	%eax, %rax
               	vpinsrd	$0x3, %eax, %xmm0, %xmm0
               	vmovdqa	%xmm3, %xmm1
               	vinserti128	$0x1, %xmm0, %ymm1, %ymm0
               	vmovups	%ymm0, (%rsp)
               	movq	<rip>, %rdi # <addr>
               	leaq	(%rsp), %rsi
               	movl	$0x20, %edx
               	vzeroupper
               	callq	<addr>
               	movq	%rax, <rip> # <addr>
               	vmovups	-0x170(%rbp), %ymm0
               	vmovq	%xmm0, %rax
               	vmovq	%rax, %xmm2
               	vmovups	-0x1b0(%rbp), %ymm1
               	vpextrq	$0x1, %xmm1, %rax
               	vpinsrq	$0x1, %rax, %xmm2, %xmm2
               	vextracti128	$0x1, %ymm0, %xmm0
               	vpextrq	$0x1, %xmm0, %rax
               	vmovq	%rax, %xmm0
               	vextracti128	$0x1, %ymm1, %xmm1
               	vmovq	%xmm1, %rax
               	vpinsrq	$0x1, %rax, %xmm0, %xmm0
               	vinserti128	$0x1, %xmm0, %ymm2, %ymm0
               	vmovups	%ymm0, (%rsp)
               	movq	<rip>, %rdi # <addr>
               	leaq	(%rsp), %rsi
               	movl	$0x20, %edx
               	vzeroupper
               	callq	<addr>
               	movq	%rax, <rip> # <addr>
               	vmovups	-0x150(%rbp), %ymm0
               	vmovdqa	%xmm0, %xmm1
               	vmovdqa	%xmm0, %xmm2
               	vpextrd	$0x3, %xmm1, %eax
               	movslq	%eax, %rax
               	vmovd	%eax, %xmm3
               	vpextrd	$0x2, %xmm1, %eax
               	movslq	%eax, %rax
               	vmovaps	%xmm3, %xmm1
               	vpinsrd	$0x1, %eax, %xmm1, %xmm1
               	vpextrd	$0x1, %xmm2, %eax
               	movslq	%eax, %rax
               	vpinsrd	$0x2, %eax, %xmm1, %xmm1
               	vmovd	%xmm2, %eax
               	movslq	%eax, %rax
               	vmovaps	%xmm1, %xmm2
               	vpinsrd	$0x3, %eax, %xmm2, %xmm2
               	vextracti128	$0x1, %ymm0, %xmm1
               	vextracti128	$0x1, %ymm0, %xmm0
               	vpextrd	$0x3, %xmm1, %eax
               	movslq	%eax, %rax
               	vmovd	%eax, %xmm3
               	vpextrd	$0x2, %xmm1, %eax
               	movslq	%eax, %rax
               	vmovaps	%xmm3, %xmm1
               	vpinsrd	$0x1, %eax, %xmm1, %xmm1
               	vpextrd	$0x1, %xmm0, %eax
               	movslq	%eax, %rax
               	vpinsrd	$0x2, %eax, %xmm1, %xmm1
               	vmovd	%xmm0, %eax
               	movslq	%eax, %rax
               	vmovaps	%xmm1, %xmm0
               	vpinsrd	$0x3, %eax, %xmm0, %xmm0
               	vmovdqa	%xmm2, %xmm1
               	vinserti128	$0x1, %xmm0, %ymm1, %ymm0
               	vmovups	%ymm0, (%rsp)
               	movq	<rip>, %rdi # <addr>
               	leaq	(%rsp), %rsi
               	movl	$0x20, %edx
               	vzeroupper
               	callq	<addr>
               	movq	%rax, <rip> # <addr>
               	vmovups	-0x170(%rbp), %ymm0
               	vpextrq	$0x1, %xmm0, %rax
               	vmovq	%rax, %xmm1
               	vmovq	%xmm0, %rax
               	vpinsrq	$0x1, %rax, %xmm1, %xmm1
               	vextracti128	$0x1, %ymm0, %xmm2
               	vpextrq	$0x1, %xmm2, %rax
               	vmovq	%rax, %xmm2
               	vextracti128	$0x1, %ymm0, %xmm0
               	vmovq	%xmm0, %rax
               	vmovaps	%xmm2, %xmm0
               	vpinsrq	$0x1, %rax, %xmm0, %xmm0
               	vinserti128	$0x1, %xmm0, %ymm1, %ymm0
               	vmovups	%ymm0, (%rsp)
               	movq	<rip>, %rdi # <addr>
               	leaq	(%rsp), %rsi
               	movl	$0x20, %edx
               	vzeroupper
               	callq	<addr>
               	movq	%rax, <rip> # <addr>
               	vmovups	-0x150(%rbp), %ymm14
               	vmovups	-0x190(%rbp), %ymm15
               	vperm2i128	$0x21, %ymm15, %ymm14, %ymm0 # ymm0 = ymm14[2,3],ymm15[0,1]
               	vmovups	%ymm0, (%rsp)
               	movq	<rip>, %rdi # <addr>
               	leaq	(%rsp), %rsi
               	movl	$0x20, %edx
               	vzeroupper
               	callq	<addr>
               	movq	%rax, <rip> # <addr>
               	vmovups	-0x170(%rbp), %ymm14
               	vmovups	-0x1b0(%rbp), %ymm15
               	vperm2i128	$0x30, %ymm15, %ymm14, %ymm0 # ymm0 = ymm14[0,1],ymm15[2,3]
               	vmovups	%ymm0, (%rsp)
               	movq	<rip>, %rdi # <addr>
               	leaq	(%rsp), %rsi
               	movl	$0x20, %edx
               	vzeroupper
               	callq	<addr>
               	movq	%rax, <rip> # <addr>
               	vmovups	-0x150(%rbp), %ymm14
               	vmovups	-0x190(%rbp), %ymm15
               	vblendps	$0xa5, %ymm15, %ymm14, %ymm0 # ymm0 = ymm15[0],ymm14[1],ymm15[2],ymm14[3,4],ymm15[5],ymm14[6],ymm15[7]
               	vmovups	%ymm0, (%rsp)
               	movq	<rip>, %rdi # <addr>
               	leaq	(%rsp), %rsi
               	movl	$0x20, %edx
               	vzeroupper
               	callq	<addr>
               	movq	%rax, <rip> # <addr>
               	vmovups	-0x170(%rbp), %ymm14
               	vmovups	-0x1b0(%rbp), %ymm15
               	vblendpd	$0x9, %ymm15, %ymm14, %ymm0 # ymm0 = ymm15[0],ymm14[1,2],ymm15[3]
               	vmovups	%ymm0, (%rsp)
               	movq	<rip>, %rdi # <addr>
               	leaq	(%rsp), %rsi
               	movl	$0x20, %edx
               	vzeroupper
               	callq	<addr>
               	movq	%rax, <rip> # <addr>
               	vmovups	-0x150(%rbp), %ymm14
               	vmovups	-0x170(%rbp), %ymm15
               	vblendvps	%ymm15, -0x190(%rbp), %ymm14, %ymm0
               	vmovups	%ymm0, (%rsp)
               	movq	<rip>, %rdi # <addr>
               	leaq	(%rsp), %rsi
               	movl	$0x20, %edx
               	vzeroupper
               	callq	<addr>
               	movq	%rax, <rip> # <addr>
               	vmovups	-0x170(%rbp), %ymm14
               	vmovups	-0x150(%rbp), %ymm15
               	vblendvpd	%ymm15, -0x1b0(%rbp), %ymm14, %ymm0
               	vmovups	%ymm0, 0x60(%rsp)
               	movq	<rip>, %rdi # <addr>
               	leaq	0x60(%rsp), %rsi
               	movl	$0x20, %edx
               	vzeroupper
               	callq	<addr>
               	movq	%rax, <rip> # <addr>
               	vmovups	-0x150(%rbp), %ymm1
               	vmovdqa	%xmm1, %xmm0
               	vmovd	%xmm0, %eax
               	movslq	%eax, %rax
               	testq	%rax, %rax
               	setl	%al
               	movzbq	%al, %rax
               	vpextrd	$0x1, %xmm0, %ecx
               	movslq	%ecx, %rcx
               	testq	%rcx, %rcx
               	setl	%cl
               	movzbq	%cl, %rcx
               	shll	%ecx
               	orl	%ecx, %eax
               	vpextrd	$0x2, %xmm0, %ecx
               	movslq	%ecx, %rcx
               	testq	%rcx, %rcx
               	setl	%cl
               	movzbq	%cl, %rcx
               	shll	$0x2, %ecx
               	orl	%ecx, %eax
               	vpextrd	$0x3, %xmm0, %ecx
               	movslq	%ecx, %rcx
               	testq	%rcx, %rcx
               	setl	%cl
               	movzbq	%cl, %rcx
               	shll	$0x3, %ecx
               	orl	%ecx, %eax
               	vextracti128	$0x1, %ymm1, %xmm0
               	vmovd	%xmm0, %ecx
               	movslq	%ecx, %rcx
               	testq	%rcx, %rcx
               	setl	%cl
               	movzbq	%cl, %rcx
               	vpextrd	$0x1, %xmm0, %edx
               	movslq	%edx, %rdx
               	testq	%rdx, %rdx
               	setl	%dl
               	movzbq	%dl, %rdx
               	shll	%edx
               	orl	%edx, %ecx
               	vpextrd	$0x2, %xmm0, %edx
               	movslq	%edx, %rdx
               	testq	%rdx, %rdx
               	setl	%dl
               	movzbq	%dl, %rdx
               	shll	$0x2, %edx
               	orl	%edx, %ecx
               	vpextrd	$0x3, %xmm0, %edx
               	movslq	%edx, %rdx
               	testq	%rdx, %rdx
               	setl	%dl
               	movzbq	%dl, %rdx
               	shll	$0x3, %edx
               	orl	%edx, %ecx
               	shll	$0x4, %ecx
               	orl	%ecx, %eax
               	movl	%eax, -0x128(%rbp)
               	movq	<rip>, %rdi # <addr>
               	leaq	-0x128(%rbp), %rsi
               	movl	$0x4, %edx
               	vzeroupper
               	callq	<addr>
               	movq	%rax, <rip> # <addr>
               	vmovups	-0x170(%rbp), %ymm0
               	vmovdqa	%xmm0, %xmm1
               	vmovq	%xmm1, %rax
               	testq	%rax, %rax
               	setl	%al
               	movzbq	%al, %rax
               	vpextrq	$0x1, %xmm1, %rcx
               	testq	%rcx, %rcx
               	setl	%cl
               	movzbq	%cl, %rcx
               	shll	%ecx
               	orl	%ecx, %eax
               	vextracti128	$0x1, %ymm0, %xmm0
               	vmovq	%xmm0, %rcx
               	testq	%rcx, %rcx
               	setl	%cl
               	movzbq	%cl, %rcx
               	vpextrq	$0x1, %xmm0, %rdx
               	testq	%rdx, %rdx
               	setl	%dl
               	movzbq	%dl, %rdx
               	shll	%edx
               	orl	%edx, %ecx
               	shll	$0x2, %ecx
               	orl	%ecx, %eax
               	movl	%eax, -0x128(%rbp)
               	movq	<rip>, %rdi # <addr>
               	leaq	-0x128(%rbp), %rsi
               	movl	$0x4, %edx
               	vzeroupper
               	callq	<addr>
               	movq	%rax, <rip> # <addr>
               	vmovups	-0x150(%rbp), %ymm1
               	vmovdqa	%xmm1, %xmm0
               	vpermilps	$0x1, %xmm0, %xmm2 # xmm2 = xmm0[1,0,0,0]
               	vpermilps	$0x1, %xmm0, %xmm3 # xmm3 = xmm0[1,0,0,0]
               	vinsertps	$0x10, %xmm3, %xmm2, %xmm2 # xmm2 = xmm2[0],xmm3[0],xmm2[2,3]
               	vpermilps	$0x3, %xmm0, %xmm3 # xmm3 = xmm0[3,0,0,0]
               	vinsertps	$0x20, %xmm3, %xmm2, %xmm2 # xmm2 = xmm2[0,1],xmm3[0],xmm2[3]
               	vpermilps	$0x3, %xmm0, %xmm0 # xmm0 = xmm0[3,0,0,0]
               	vinsertps	$0x30, %xmm0, %xmm2, %xmm2 # xmm2 = xmm2[0,1,2],xmm0[0]
               	vextracti128	$0x1, %ymm1, %xmm0
               	vpermilps	$0x1, %xmm0, %xmm1 # xmm1 = xmm0[1,0,0,0]
               	vpermilps	$0x1, %xmm0, %xmm3 # xmm3 = xmm0[1,0,0,0]
               	vinsertps	$0x10, %xmm3, %xmm1, %xmm1 # xmm1 = xmm1[0],xmm3[0],xmm1[2,3]
               	vpermilps	$0x3, %xmm0, %xmm3 # xmm3 = xmm0[3,0,0,0]
               	vinsertps	$0x20, %xmm3, %xmm1, %xmm1 # xmm1 = xmm1[0,1],xmm3[0],xmm1[3]
               	vpermilps	$0x3, %xmm0, %xmm0 # xmm0 = xmm0[3,0,0,0]
               	vinsertps	$0x30, %xmm0, %xmm1, %xmm0 # xmm0 = xmm1[0,1,2],xmm0[0]
               	vmovdqa	%xmm2, %xmm1
               	vinserti128	$0x1, %xmm0, %ymm1, %ymm0
               	vmovups	%ymm0, 0x80(%rsp)
               	movq	<rip>, %rdi # <addr>
               	leaq	0x80(%rsp), %rsi
               	movl	$0x20, %edx
               	vzeroupper
               	callq	<addr>
               	movq	%rax, <rip> # <addr>
               	vmovups	-0x190(%rbp), %ymm1
               	vmovdqa	%xmm1, %xmm0
               	vmovaps	%xmm0, %xmm2
               	vmovaps	%xmm0, %xmm3
               	vinsertps	$0x10, %xmm3, %xmm2, %xmm2 # xmm2 = xmm2[0],xmm3[0],xmm2[2,3]
               	vpermilps	$0x2, %xmm0, %xmm3 # xmm3 = xmm0[2,0,0,0]
               	vinsertps	$0x20, %xmm3, %xmm2, %xmm2 # xmm2 = xmm2[0,1],xmm3[0],xmm2[3]
               	vpermilps	$0x2, %xmm0, %xmm0 # xmm0 = xmm0[2,0,0,0]
               	vinsertps	$0x30, %xmm0, %xmm2, %xmm2 # xmm2 = xmm2[0,1,2],xmm0[0]
               	vextracti128	$0x1, %ymm1, %xmm0
               	vmovaps	%xmm0, %xmm1
               	vmovaps	%xmm0, %xmm3
               	vinsertps	$0x10, %xmm3, %xmm1, %xmm1 # xmm1 = xmm1[0],xmm3[0],xmm1[2,3]
               	vpermilps	$0x2, %xmm0, %xmm3 # xmm3 = xmm0[2,0,0,0]
               	vinsertps	$0x20, %xmm3, %xmm1, %xmm1 # xmm1 = xmm1[0,1],xmm3[0],xmm1[3]
               	vpermilps	$0x2, %xmm0, %xmm0 # xmm0 = xmm0[2,0,0,0]
               	vinsertps	$0x30, %xmm0, %xmm1, %xmm0 # xmm0 = xmm1[0,1,2],xmm0[0]
               	vmovdqa	%xmm2, %xmm1
               	vinserti128	$0x1, %xmm0, %ymm1, %ymm0
               	vmovups	%ymm0, (%rsp)
               	movq	<rip>, %rdi # <addr>
               	leaq	(%rsp), %rsi
               	movl	$0x20, %edx
               	vzeroupper
               	callq	<addr>
               	movq	%rax, <rip> # <addr>
               	vmovups	-0x170(%rbp), %ymm0
               	vmovdqa	%xmm0, %xmm1
               	vmovapd	%xmm1, %xmm2
               	vunpcklpd	%xmm1, %xmm2, %xmm1 # xmm1 = xmm2[0],xmm1[0]
               	vextracti128	$0x1, %ymm0, %xmm0
               	vmovapd	%xmm0, %xmm2
               	vunpcklpd	%xmm0, %xmm2, %xmm0 # xmm0 = xmm2[0],xmm0[0]
               	vmovdqa	%xmm1, %xmm1
               	vinserti128	$0x1, %xmm0, %ymm1, %ymm0
               	vmovups	%ymm0, (%rsp)
               	movq	<rip>, %rdi # <addr>
               	leaq	(%rsp), %rsi
               	movl	$0x20, %edx
               	vzeroupper
               	callq	<addr>
               	movq	%rax, <rip> # <addr>
               	vmovdqu	-0x140(%rbp), %xmm0
               	vmovups	%xmm0, (%rsp)
               	movq	<rip>, %rdi # <addr>
               	leaq	(%rsp), %rsi
               	movl	$0x10, %edx
               	vzeroupper
               	callq	<addr>
               	movq	%rax, <rip> # <addr>
               	vmovdqu	-0x1b0(%rbp), %xmm0
               	vmovups	-0x170(%rbp), %ymm14
               	vinserti128	$0x1, %xmm0, %ymm14, %ymm0
               	vmovups	%ymm0, (%rsp)
               	movq	<rip>, %rdi # <addr>
               	leaq	(%rsp), %rsi
               	movl	$0x20, %edx
               	vzeroupper
               	callq	<addr>
               	movq	%rax, <rip> # <addr>
               	vmovups	-0x150(%rbp), %ymm14
               	vpextrd	$0x3, %xmm14, %eax
               	movslq	%eax, %rax
               	vmovd	%eax, %xmm0
               	vpbroadcastd	%xmm0, %ymm0
               	vmovups	%ymm0, (%rsp)
               	movq	<rip>, %rdi # <addr>
               	leaq	(%rsp), %rsi
               	movl	$0x20, %edx
               	vzeroupper
               	callq	<addr>
               	movq	%rax, <rip> # <addr>
               	vmovups	-0x150(%rbp), %ymm14
               	vmovups	%ymm14, (%rsp)
               	movq	<rip>, %rdi # <addr>
               	leaq	(%rsp), %rsi
               	movl	$0x20, %edx
               	vzeroupper
               	callq	<addr>
               	movq	%rax, <rip> # <addr>
               	vmovups	-0x190(%rbp), %ymm14
               	vmovaps	%xmm14, %xmm0
               	vmovss	%xmm0, -0x128(%rbp)
               	movq	<rip>, %rdi # <addr>
               	leaq	-0x128(%rbp), %rsi
               	movl	$0x4, %edx
               	vzeroupper
               	callq	<addr>
               	movq	%rax, <rip> # <addr>
               	leave
               	retq

<fused>:
               	pushq	%rbp
               	movq	%rsp, %rbp
               	subq	$0x130, %rsp            # imm = 0x130
               	subq	$0x20, %rsp
               	andq	$-0x20, %rsp
               	vmovdqa	%xmm0, %xmm6
               	vmovdqa	%xmm1, %xmm14
               	vmovups	%xmm14, -0x30(%rbp)
               	vmovdqa	%xmm2, %xmm7
               	vmovdqa	%xmm3, %xmm14
               	vmovups	%xmm14, -0x20(%rbp)
               	vmovdqa	%xmm4, %xmm14
               	vmovups	%xmm14, -0x40(%rbp)
               	vmovdqa	%xmm5, %xmm14
               	vmovups	%xmm14, -0x50(%rbp)
               	vmovups	%ymm0, -0x70(%rbp)
               	vmovups	%ymm1, -0x90(%rbp)
               	vmovups	%ymm2, -0xb0(%rbp)
               	vmovups	%ymm3, -0xd0(%rbp)
               	vmovups	%ymm4, -0xf0(%rbp)
               	vmovups	%ymm5, -0x110(%rbp)
               	vmovups	%xmm6, -0x120(%rbp)
               	vmovups	%xmm7, -0x130(%rbp)
               	movl	$0x3d, %edi
               	vzeroupper
               	callq	<addr>
               	vmovups	-0x70(%rbp), %ymm0
               	vmovups	-0x90(%rbp), %ymm1
               	vmovups	-0xb0(%rbp), %ymm2
               	vmovups	-0xd0(%rbp), %ymm3
               	vmovups	-0xf0(%rbp), %ymm4
               	vmovups	-0x110(%rbp), %ymm5
               	vmovups	-0x120(%rbp), %xmm6
               	vmovups	-0x130(%rbp), %xmm7
               	vmovaps	%ymm2, %ymm8
               	vfmadd231ps	%ymm1, %ymm0, %ymm8 # ymm8 = (ymm0 * ymm1) + ymm8
               	vmovups	%ymm8, (%rsp)
               	movq	<rip>, %rdi # <addr>
               	movabsq	$0x100000001b3, %rsi    # imm = 0x100000001B3
               	xorl	%eax, %eax
               	movzbq	(%rsp,%rax), %rcx
               	xorq	%rdi, %rcx
               	imulq	%rsi, %rcx
               	movzbq	0x1(%rsp,%rax), %rdi
               	xorq	%rdi, %rcx
               	imulq	%rsi, %rcx
               	movzbq	0x2(%rsp,%rax), %rdi
               	xorq	%rdi, %rcx
               	imulq	%rsi, %rcx
               	movzbq	0x3(%rsp,%rax), %rdi
               	xorq	%rdi, %rcx
               	movq	%rcx, %rdi
               	imulq	%rsi, %rdi
               	addq	$0x4, %rax
               	cmpl	$0x20, %eax
               	jl	<addr>
               	movq	%rdi, <rip> # <addr>
               	vmovaps	%ymm2, %ymm8
               	vfmsub231ps	%ymm1, %ymm0, %ymm8 # ymm8 = (ymm0 * ymm1) - ymm8
               	vmovups	%ymm8, (%rsp)
               	movq	<rip>, %rdi # <addr>
               	movabsq	$0x100000001b3, %rsi    # imm = 0x100000001B3
               	xorl	%eax, %eax
               	movzbq	(%rsp,%rax), %rcx
               	xorq	%rdi, %rcx
               	imulq	%rsi, %rcx
               	movzbq	0x1(%rsp,%rax), %rdi
               	xorq	%rdi, %rcx
               	imulq	%rsi, %rcx
               	movzbq	0x2(%rsp,%rax), %rdi
               	xorq	%rdi, %rcx
               	imulq	%rsi, %rcx
               	movzbq	0x3(%rsp,%rax), %rdi
               	xorq	%rdi, %rcx
               	movq	%rcx, %rdi
               	imulq	%rsi, %rdi
               	addq	$0x4, %rax
               	cmpl	$0x20, %eax
               	jl	<addr>
               	movq	%rdi, <rip> # <addr>
               	vmovaps	%ymm2, %ymm8
               	vfnmadd231ps	%ymm1, %ymm0, %ymm8 # ymm8 = -(ymm0 * ymm1) + ymm8
               	vmovups	%ymm8, (%rsp)
               	movq	<rip>, %rdi # <addr>
               	movabsq	$0x100000001b3, %rsi    # imm = 0x100000001B3
               	xorl	%eax, %eax
               	movzbq	(%rsp,%rax), %rcx
               	xorq	%rdi, %rcx
               	imulq	%rsi, %rcx
               	movzbq	0x1(%rsp,%rax), %rdi
               	xorq	%rdi, %rcx
               	imulq	%rsi, %rcx
               	movzbq	0x2(%rsp,%rax), %rdi
               	xorq	%rdi, %rcx
               	imulq	%rsi, %rcx
               	movzbq	0x3(%rsp,%rax), %rdi
               	xorq	%rdi, %rcx
               	movq	%rcx, %rdi
               	imulq	%rsi, %rdi
               	addq	$0x4, %rax
               	cmpl	$0x20, %eax
               	jl	<addr>
               	movq	%rdi, <rip> # <addr>
               	vmovaps	%ymm2, %ymm8
               	vfnmsub231ps	%ymm1, %ymm0, %ymm8 # ymm8 = -(ymm0 * ymm1) - ymm8
               	vmovups	%ymm8, (%rsp)
               	movq	<rip>, %rdi # <addr>
               	movabsq	$0x100000001b3, %rsi    # imm = 0x100000001B3
               	xorl	%eax, %eax
               	movzbq	(%rsp,%rax), %rcx
               	xorq	%rdi, %rcx
               	imulq	%rsi, %rcx
               	movzbq	0x1(%rsp,%rax), %rdi
               	xorq	%rdi, %rcx
               	imulq	%rsi, %rcx
               	movzbq	0x2(%rsp,%rax), %rdi
               	xorq	%rdi, %rcx
               	imulq	%rsi, %rcx
               	movzbq	0x3(%rsp,%rax), %rdi
               	xorq	%rdi, %rcx
               	movq	%rcx, %rdi
               	imulq	%rsi, %rdi
               	addq	$0x4, %rax
               	cmpl	$0x20, %eax
               	jl	<addr>
               	movq	%rdi, <rip> # <addr>
               	vmovaps	%ymm2, %ymm8
               	vfmaddsub231ps	%ymm1, %ymm0, %ymm8 # ymm8 = (ymm0 * ymm1) +/- ymm8
               	vmovups	%ymm8, (%rsp)
               	movq	<rip>, %rdi # <addr>
               	movabsq	$0x100000001b3, %rsi    # imm = 0x100000001B3
               	xorl	%eax, %eax
               	movzbq	(%rsp,%rax), %rcx
               	xorq	%rdi, %rcx
               	imulq	%rsi, %rcx
               	movzbq	0x1(%rsp,%rax), %rdi
               	xorq	%rdi, %rcx
               	imulq	%rsi, %rcx
               	movzbq	0x2(%rsp,%rax), %rdi
               	xorq	%rdi, %rcx
               	imulq	%rsi, %rcx
               	movzbq	0x3(%rsp,%rax), %rdi
               	xorq	%rdi, %rcx
               	movq	%rcx, %rdi
               	imulq	%rsi, %rdi
               	addq	$0x4, %rax
               	cmpl	$0x20, %eax
               	jl	<addr>
               	movq	%rdi, <rip> # <addr>
               	vfmsubadd231ps	%ymm1, %ymm0, %ymm2 # ymm2 = (ymm0 * ymm1) -/+ ymm2
               	vmovups	%ymm2, (%rsp)
               	movq	<rip>, %rdi # <addr>
               	movabsq	$0x100000001b3, %rsi    # imm = 0x100000001B3
               	xorl	%eax, %eax
               	movzbq	(%rsp,%rax), %rcx
               	xorq	%rdi, %rcx
               	imulq	%rsi, %rcx
               	movzbq	0x1(%rsp,%rax), %rdi
               	xorq	%rdi, %rcx
               	imulq	%rsi, %rcx
               	movzbq	0x2(%rsp,%rax), %rdi
               	xorq	%rdi, %rcx
               	imulq	%rsi, %rcx
               	movzbq	0x3(%rsp,%rax), %rdi
               	xorq	%rdi, %rcx
               	movq	%rcx, %rdi
               	imulq	%rsi, %rdi
               	addq	$0x4, %rax
               	cmpl	$0x20, %eax
               	jl	<addr>
               	movq	%rdi, <rip> # <addr>
               	vmovups	-0x30(%rbp), %xmm1
               	vmovaps	%xmm7, %xmm0
               	vfmadd231ps	%xmm1, %xmm6, %xmm0 # xmm0 = (xmm6 * xmm1) + xmm0
               	vmovups	%xmm0, (%rsp)
               	movq	<rip>, %rax # <addr>
               	vpextrb	$0x0, %xmm0, %ecx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	vpextrb	$0x1, %xmm0, %ecx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	vpextrb	$0x2, %xmm0, %ecx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	vpextrb	$0x3, %xmm0, %ecx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	vpextrb	$0x4, %xmm0, %ecx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0x5(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0x6(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0x7(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0x8(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0x9(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0xa(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0xb(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0xc(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0xd(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0xe(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0xf(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movq	%rax, <rip> # <addr>
               	vmovaps	%xmm7, %xmm0
               	vfnmsub231ps	%xmm1, %xmm6, %xmm0 # xmm0 = -(xmm6 * xmm1) - xmm0
               	vmovups	%xmm0, (%rsp)
               	movq	<rip>, %rax # <addr>
               	vpextrb	$0x0, %xmm0, %ecx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	vpextrb	$0x1, %xmm0, %ecx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	vpextrb	$0x2, %xmm0, %ecx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	vpextrb	$0x3, %xmm0, %ecx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	vpextrb	$0x4, %xmm0, %ecx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0x5(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0x6(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0x7(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0x8(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0x9(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0xa(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0xb(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0xc(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0xd(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0xe(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0xf(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movq	%rax, <rip> # <addr>
               	vmovaps	%xmm6, %xmm0
               	vmovaps	%xmm7, %xmm2
               	vfmadd213ss	%xmm2, %xmm1, %xmm0 # xmm0 = (xmm1 * xmm0) + xmm2
               	vinsertps	$0x0, %xmm0, %xmm6, %xmm0 # xmm0 = xmm0[0],xmm6[1,2,3]
               	vmovups	%xmm0, (%rsp)
               	movq	<rip>, %rax # <addr>
               	vpextrb	$0x0, %xmm0, %ecx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	vpextrb	$0x1, %xmm0, %ecx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	vpextrb	$0x2, %xmm0, %ecx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	vpextrb	$0x3, %xmm0, %ecx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	vpextrb	$0x4, %xmm6, %ecx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0x5(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0x6(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0x7(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0x8(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0x9(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0xa(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0xb(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0xc(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0xd(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0xe(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0xf(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movq	%rax, <rip> # <addr>
               	vmovaps	%xmm6, %xmm0
               	vmovups	-0x30(%rbp), %xmm14
               	vmovaps	%xmm14, %xmm1
               	vxorpd	<rip>, %xmm7, %xmm2 # <addr>
               	vfmadd213ss	%xmm2, %xmm1, %xmm0 # xmm0 = (xmm1 * xmm0) + xmm2
               	vinsertps	$0x0, %xmm0, %xmm6, %xmm0 # xmm0 = xmm0[0],xmm6[1,2,3]
               	vmovups	%xmm0, (%rsp)
               	movq	<rip>, %rax # <addr>
               	vpextrb	$0x0, %xmm0, %ecx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	vpextrb	$0x1, %xmm0, %ecx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	vpextrb	$0x2, %xmm0, %ecx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	vpextrb	$0x3, %xmm0, %ecx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	vpextrb	$0x4, %xmm6, %ecx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0x5(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0x6(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0x7(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0x8(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0x9(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0xa(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0xb(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0xc(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0xd(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0xe(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0xf(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movq	%rax, <rip> # <addr>
               	vmovups	%ymm3, -0xd0(%rbp)
               	vmovups	%ymm4, -0xf0(%rbp)
               	vmovups	%ymm5, -0x110(%rbp)
               	vmovups	%xmm6, -0x120(%rbp)
               	movl	$0x3d, %edi
               	vzeroupper
               	callq	<addr>
               	vmovups	-0xd0(%rbp), %ymm3
               	vmovups	-0xf0(%rbp), %ymm4
               	vmovups	-0x110(%rbp), %ymm5
               	vmovups	-0x120(%rbp), %xmm6
               	movl	%eax, %ecx
               	andl	$0x1, %ecx
               	testl	%ecx, %ecx
               	sete	%cl
               	movzbq	%cl, %rcx
               	testl	%ecx, %ecx
               	sete	%cl
               	movzbq	%cl, %rcx
               	movl	%eax, %edx
               	andl	$0x4, %edx
               	testl	%edx, %edx
               	sete	%dl
               	movzbq	%dl, %rdx
               	testl	%edx, %edx
               	sete	%dl
               	movzbq	%dl, %rdx
               	shll	%edx
               	orl	%edx, %ecx
               	movl	%eax, %edx
               	andl	$0x8, %edx
               	testl	%edx, %edx
               	sete	%dl
               	movzbq	%dl, %rdx
               	testl	%edx, %edx
               	sete	%dl
               	movzbq	%dl, %rdx
               	shll	$0x2, %edx
               	orl	%edx, %ecx
               	movl	%eax, %edx
               	andl	$0x10, %edx
               	testl	%edx, %edx
               	sete	%dl
               	movzbq	%dl, %rdx
               	testl	%edx, %edx
               	sete	%dl
               	movzbq	%dl, %rdx
               	shll	$0x3, %edx
               	orl	%edx, %ecx
               	andl	$0x20, %eax
               	testl	%eax, %eax
               	sete	%al
               	movzbq	%al, %rax
               	testl	%eax, %eax
               	sete	%al
               	movzbq	%al, %rax
               	shll	$0x4, %eax
               	orl	%eax, %ecx
               	movl	%ecx, -0x8(%rbp)
               	movq	<rip>, %rax # <addr>
               	movzbq	-0x8(%rbp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	-0x7(%rbp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	-0x6(%rbp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	-0x5(%rbp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movq	%rax, <rip> # <addr>
               	vmovups	%ymm3, -0xd0(%rbp)
               	vmovups	%ymm4, -0xf0(%rbp)
               	vmovups	%ymm5, -0x110(%rbp)
               	vmovups	%xmm6, -0x120(%rbp)
               	movl	$0x3d, %edi
               	callq	<addr>
               	vmovups	-0xd0(%rbp), %ymm3
               	vmovups	-0xf0(%rbp), %ymm4
               	vmovups	-0x110(%rbp), %ymm5
               	vmovups	-0x120(%rbp), %xmm6
               	vmovaps	%ymm5, %ymm0
               	vfmadd231pd	%ymm4, %ymm3, %ymm0 # ymm0 = (ymm3 * ymm4) + ymm0
               	vmovups	%ymm0, (%rsp)
               	movq	<rip>, %rdi # <addr>
               	movabsq	$0x100000001b3, %rsi    # imm = 0x100000001B3
               	xorl	%eax, %eax
               	movzbq	(%rsp,%rax), %rcx
               	xorq	%rdi, %rcx
               	imulq	%rsi, %rcx
               	movzbq	0x1(%rsp,%rax), %rdi
               	xorq	%rdi, %rcx
               	imulq	%rsi, %rcx
               	movzbq	0x2(%rsp,%rax), %rdi
               	xorq	%rdi, %rcx
               	imulq	%rsi, %rcx
               	movzbq	0x3(%rsp,%rax), %rdi
               	xorq	%rdi, %rcx
               	movq	%rcx, %rdi
               	imulq	%rsi, %rdi
               	addq	$0x4, %rax
               	cmpl	$0x20, %eax
               	jl	<addr>
               	movq	%rdi, <rip> # <addr>
               	vmovaps	%ymm5, %ymm0
               	vfmsub231pd	%ymm4, %ymm3, %ymm0 # ymm0 = (ymm3 * ymm4) - ymm0
               	vmovups	%ymm0, (%rsp)
               	movq	<rip>, %rdi # <addr>
               	movabsq	$0x100000001b3, %rsi    # imm = 0x100000001B3
               	xorl	%eax, %eax
               	movzbq	(%rsp,%rax), %rcx
               	xorq	%rdi, %rcx
               	imulq	%rsi, %rcx
               	movzbq	0x1(%rsp,%rax), %rdi
               	xorq	%rdi, %rcx
               	imulq	%rsi, %rcx
               	movzbq	0x2(%rsp,%rax), %rdi
               	xorq	%rdi, %rcx
               	imulq	%rsi, %rcx
               	movzbq	0x3(%rsp,%rax), %rdi
               	xorq	%rdi, %rcx
               	movq	%rcx, %rdi
               	imulq	%rsi, %rdi
               	addq	$0x4, %rax
               	cmpl	$0x20, %eax
               	jl	<addr>
               	movq	%rdi, <rip> # <addr>
               	vmovaps	%ymm5, %ymm0
               	vfnmadd231pd	%ymm4, %ymm3, %ymm0 # ymm0 = -(ymm3 * ymm4) + ymm0
               	vmovups	%ymm0, (%rsp)
               	movq	<rip>, %rcx # <addr>
               	movabsq	$0x100000001b3, %rsi    # imm = 0x100000001B3
               	xorl	%eax, %eax
               	movzbq	(%rsp,%rax), %rdi
               	xorq	%rdi, %rcx
               	imulq	%rsi, %rcx
               	incq	%rax
               	cmpl	$0x20, %eax
               	jl	<addr>
               	movq	%rcx, <rip> # <addr>
               	vmovaps	%ymm5, %ymm0
               	vfnmsub231pd	%ymm4, %ymm3, %ymm0 # ymm0 = -(ymm3 * ymm4) - ymm0
               	vmovups	%ymm0, (%rsp)
               	movq	<rip>, %rcx # <addr>
               	movabsq	$0x100000001b3, %rsi    # imm = 0x100000001B3
               	xorl	%eax, %eax
               	movzbq	(%rsp,%rax), %rdi
               	xorq	%rdi, %rcx
               	imulq	%rsi, %rcx
               	incq	%rax
               	cmpl	$0x20, %eax
               	jl	<addr>
               	movq	%rcx, <rip> # <addr>
               	vmovaps	%ymm5, %ymm0
               	vfmaddsub231pd	%ymm4, %ymm3, %ymm0 # ymm0 = (ymm3 * ymm4) +/- ymm0
               	vmovups	%ymm0, (%rsp)
               	movq	<rip>, %rcx # <addr>
               	movabsq	$0x100000001b3, %rsi    # imm = 0x100000001B3
               	xorl	%eax, %eax
               	movzbq	(%rsp,%rax), %rdi
               	xorq	%rdi, %rcx
               	imulq	%rsi, %rcx
               	incq	%rax
               	cmpl	$0x20, %eax
               	jl	<addr>
               	movq	%rcx, <rip> # <addr>
               	vfmsubadd231pd	%ymm4, %ymm3, %ymm5 # ymm5 = (ymm3 * ymm4) -/+ ymm5
               	vmovups	%ymm5, (%rsp)
               	movq	<rip>, %rcx # <addr>
               	movabsq	$0x100000001b3, %rsi    # imm = 0x100000001B3
               	xorl	%eax, %eax
               	vzeroupper
               	movzbq	(%rsp,%rax), %rdi
               	xorq	%rdi, %rcx
               	imulq	%rsi, %rcx
               	incq	%rax
               	cmpl	$0x20, %eax
               	jl	<addr>
               	movq	%rcx, <rip> # <addr>
               	vmovups	-0x50(%rbp), %xmm1
               	vmovups	-0x20(%rbp), %xmm2
               	vmovups	-0x40(%rbp), %xmm3
               	vmovaps	%xmm1, %xmm0
               	vfmadd231pd	%xmm3, %xmm2, %xmm0 # xmm0 = (xmm2 * xmm3) + xmm0
               	vmovups	%xmm0, (%rsp)
               	movq	<rip>, %rax # <addr>
               	vpextrb	$0x0, %xmm0, %ecx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	vpextrb	$0x1, %xmm0, %ecx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	vpextrb	$0x2, %xmm0, %ecx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	vpextrb	$0x3, %xmm0, %ecx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	vpextrb	$0x4, %xmm0, %ecx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0x5(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0x6(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0x7(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0x8(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0x9(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0xa(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0xb(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0xc(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0xd(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0xe(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0xf(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movq	%rax, <rip> # <addr>
               	vmovaps	%xmm1, %xmm0
               	vfnmadd231pd	%xmm3, %xmm2, %xmm0 # xmm0 = -(xmm2 * xmm3) + xmm0
               	vmovups	%xmm0, (%rsp)
               	movq	<rip>, %rax # <addr>
               	vpextrb	$0x0, %xmm0, %ecx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	vpextrb	$0x1, %xmm0, %ecx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	vpextrb	$0x2, %xmm0, %ecx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	vpextrb	$0x3, %xmm0, %ecx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	vpextrb	$0x4, %xmm0, %ecx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0x5(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0x6(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0x7(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0x8(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0x9(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0xa(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0xb(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0xc(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0xd(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0xe(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0xf(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movq	%rax, <rip> # <addr>
               	vxorpd	<rip>, %xmm2, %xmm0 # <addr>
               	vfmadd213sd	%xmm1, %xmm3, %xmm0 # xmm0 = (xmm3 * xmm0) + xmm1
               	vmovups	-0x20(%rbp), %xmm1
               	vmovq	%xmm0, %r11
               	vmovaps	%xmm1, %xmm0
               	vpinsrq	$0x0, %r11, %xmm0, %xmm0
               	vmovups	%xmm0, (%rsp)
               	movq	<rip>, %rax # <addr>
               	vpextrb	$0x0, %xmm0, %ecx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	vpextrb	$0x1, %xmm0, %ecx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	vpextrb	$0x2, %xmm0, %ecx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	vpextrb	$0x3, %xmm0, %ecx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	vpextrb	$0x4, %xmm0, %ecx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0x5(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0x6(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0x7(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0x8(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0x9(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0xa(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0xb(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0xc(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0xd(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0xe(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0xf(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movq	%rax, <rip> # <addr>
               	vxorpd	<rip>, %xmm1, %xmm0 # <addr>
               	vmovups	-0x40(%rbp), %xmm14
               	vmovapd	%xmm14, %xmm1
               	vmovups	-0x50(%rbp), %xmm14
               	vmovapd	%xmm14, %xmm2
               	vxorpd	<rip>, %xmm2, %xmm2 # <addr>
               	vfmadd213sd	%xmm2, %xmm1, %xmm0 # xmm0 = (xmm1 * xmm0) + xmm2
               	vmovq	%xmm0, %r11
               	vmovups	-0x20(%rbp), %xmm0
               	vpinsrq	$0x0, %r11, %xmm0, %xmm0
               	vmovups	%xmm0, (%rsp)
               	movq	<rip>, %rax # <addr>
               	vpextrb	$0x0, %xmm0, %ecx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	vpextrb	$0x1, %xmm0, %ecx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	vpextrb	$0x2, %xmm0, %ecx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	vpextrb	$0x3, %xmm0, %ecx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	vpextrb	$0x4, %xmm0, %ecx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0x5(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0x6(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0x7(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0x8(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0x9(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0xa(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0xb(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0xc(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0xd(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0xe(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	0xf(%rsp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movq	%rax, <rip> # <addr>
               	vmovups	%xmm6, -0x120(%rbp)
               	movl	$0x3d, %edi
               	callq	<addr>
               	vmovups	-0x120(%rbp), %xmm6
               	movl	%eax, %ecx
               	andl	$0x1, %ecx
               	testl	%ecx, %ecx
               	sete	%cl
               	movzbq	%cl, %rcx
               	testl	%ecx, %ecx
               	sete	%cl
               	movzbq	%cl, %rcx
               	movl	%eax, %edx
               	andl	$0x4, %edx
               	testl	%edx, %edx
               	sete	%dl
               	movzbq	%dl, %rdx
               	testl	%edx, %edx
               	sete	%dl
               	movzbq	%dl, %rdx
               	shll	%edx
               	orl	%edx, %ecx
               	movl	%eax, %edx
               	andl	$0x8, %edx
               	testl	%edx, %edx
               	sete	%dl
               	movzbq	%dl, %rdx
               	testl	%edx, %edx
               	sete	%dl
               	movzbq	%dl, %rdx
               	shll	$0x2, %edx
               	orl	%edx, %ecx
               	movl	%eax, %edx
               	andl	$0x10, %edx
               	testl	%edx, %edx
               	sete	%dl
               	movzbq	%dl, %rdx
               	testl	%edx, %edx
               	sete	%dl
               	movzbq	%dl, %rdx
               	shll	$0x3, %edx
               	orl	%edx, %ecx
               	andl	$0x20, %eax
               	testl	%eax, %eax
               	sete	%al
               	movzbq	%al, %rax
               	testl	%eax, %eax
               	sete	%al
               	movzbq	%al, %rax
               	shll	$0x4, %eax
               	orl	%eax, %ecx
               	movl	%ecx, -0x8(%rbp)
               	movq	<rip>, %rax # <addr>
               	movzbq	-0x8(%rbp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	-0x7(%rbp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	-0x6(%rbp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	-0x5(%rbp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movq	%rax, <rip> # <addr>
               	leaq	<rip>, %rax # <addr>
               	vmovups	(%rax), %ymm0
               	vmovups	%ymm0, (%rsp)
               	movq	<rip>, %rcx # <addr>
               	movabsq	$0x100000001b3, %rsi    # imm = 0x100000001B3
               	xorl	%eax, %eax
               	vzeroupper
               	movzbq	(%rsp,%rax), %rdi
               	xorq	%rdi, %rcx
               	imulq	%rsi, %rcx
               	incq	%rax
               	cmpl	$0x20, %eax
               	jl	<addr>
               	movq	%rcx, <rip> # <addr>
               	leaq	<rip>, %rax # <addr>
               	vmovups	(%rax), %ymm0
               	vmovups	%ymm0, (%rsp)
               	movq	<rip>, %rcx # <addr>
               	movabsq	$0x100000001b3, %rsi    # imm = 0x100000001B3
               	xorl	%eax, %eax
               	vzeroupper
               	movzbq	(%rsp,%rax), %rdi
               	xorq	%rdi, %rcx
               	imulq	%rsi, %rcx
               	incq	%rax
               	cmpl	$0x20, %eax
               	jl	<addr>
               	movq	%rcx, <rip> # <addr>
               	vmovsd	<rip>, %xmm0 # <addr>
               	vbroadcastsd	%xmm0, %ymm0
               	vmovups	%ymm0, (%rsp)
               	movq	<rip>, %rcx # <addr>
               	movabsq	$0x100000001b3, %rsi    # imm = 0x100000001B3
               	xorl	%eax, %eax
               	vzeroupper
               	movzbq	(%rsp,%rax), %rdi
               	xorq	%rdi, %rcx
               	imulq	%rsi, %rcx
               	incq	%rax
               	cmpl	$0x20, %eax
               	jl	<addr>
               	movq	%rcx, <rip> # <addr>
               	vmovdqa	%xmm6, %xmm0
               	vmovups	-0x30(%rbp), %xmm15
               	vinserti128	$0x1, %xmm15, %ymm0, %ymm0
               	vmovups	%ymm0, (%rsp)
               	movq	<rip>, %rcx # <addr>
               	movabsq	$0x100000001b3, %rsi    # imm = 0x100000001B3
               	xorl	%eax, %eax
               	vzeroupper
               	movzbq	(%rsp,%rax), %rdi
               	xorq	%rdi, %rcx
               	imulq	%rsi, %rcx
               	incq	%rax
               	cmpl	$0x20, %eax
               	jl	<addr>
               	movq	%rcx, <rip> # <addr>
               	vmovups	-0x20(%rbp), %xmm15
               	vmovdqa	%xmm15, %xmm0
               	vmovups	-0x40(%rbp), %xmm15
               	vinserti128	$0x1, %xmm15, %ymm0, %ymm0
               	vmovups	%ymm0, (%rsp)
               	movq	<rip>, %rcx # <addr>
               	movabsq	$0x100000001b3, %rsi    # imm = 0x100000001B3
               	xorl	%eax, %eax
               	vzeroupper
               	movzbq	(%rsp,%rax), %rdi
               	xorq	%rdi, %rcx
               	imulq	%rsi, %rcx
               	incq	%rax
               	cmpl	$0x20, %eax
               	jl	<addr>
               	movq	%rcx, <rip> # <addr>
               	leave
               	retq

<main>:
               	subq	$0x18, %rsp
               	pushq	%rbp
               	pushq	%rbx
               	movabsq	$-0x340d631b7bdddcdb, %rax # imm = 0xCBF29CE484222325
               	movq	%rax, <rip> # <addr>
               	movq	%rax, <rip> # <addr>
               	movq	%rax, <rip> # <addr>
               	movq	%rax, <rip> # <addr>
               	movq	%rax, <rip> # <addr>
               	movq	%rax, <rip> # <addr>
               	movq	%rax, <rip> # <addr>
               	movq	%rax, <rip> # <addr>
               	xorl	%ebp, %ebp
               	leaq	<rip>, %rax # <addr>
               	movl	(%rax,%rbp,4), %edi
               	callq	<addr>
               	xorl	%ebx, %ebx
               	jmp	<addr>
               	vmovq	%rax, %xmm6
               	vmovaps	%xmm8, %xmm7
               	vunpcklpd	%xmm6, %xmm7, %xmm6 # xmm6 = xmm7[0],xmm6[0]
               	vinserti128	$0x1, %xmm6, %ymm5, %ymm5
               	callq	<addr>
               	vzeroupper
               	incl	%ebx
               	nopw	(%rax,%rax)
               	cmpl	$0x96, %ebx
               	jge	<addr>
               	movq	<rip>, %rax # <addr>
               	movq	%rax, %rcx
               	shrq	$0xc, %rcx
               	xorq	%rcx, %rax
               	movq	%rax, %rcx
               	shlq	$0x19, %rcx
               	xorq	%rcx, %rax
               	movq	%rax, %rcx
               	shrq	$0x1b, %rcx
               	xorq	%rcx, %rax
               	movq	%rax, <rip> # <addr>
               	movabsq	$-0x61c8864680b583eb, %r11 # imm = 0x9E3779B97F4A7C15
               	imulq	%r11, %rax
               	movq	%rax, %rcx
               	shrq	$0x3c, %rcx
               	cmpl	$0x5, %ecx
               	jae	<addr>
               	leaq	<rip>, %rdx # <addr>
               	shrq	$0x20, %rax
               	movq	%rax, %rcx
               	shrq	$0x2, %rcx
               	imulq	$0x55555556, %rcx, %rcx # imm = 0x55555556
               	shrq	$0x20, %rcx
               	imulq	$0xc, %rcx, %rcx
               	subq	%rcx, %rax
               	movl	(%rdx,%rax,4), %eax
               	movl	%eax, %ecx
               	andl	$0x7f800000, %ecx       # imm = 0x7F800000
               	cmpl	$0x7f800000, %ecx       # imm = 0x7F800000
               	jne	<addr>
               	testl	$0x7fffff, %eax         # imm = 0x7FFFFF
               	je	<addr>
               	orl	$0x400000, %eax         # imm = 0x400000
               	movl	%eax, 0x18(%rsp)
               	vmovss	0x18(%rsp), %xmm0
               	movq	<rip>, %rax # <addr>
               	movq	%rax, %rcx
               	shrq	$0xc, %rcx
               	xorq	%rcx, %rax
               	movq	%rax, %rcx
               	shlq	$0x19, %rcx
               	xorq	%rcx, %rax
               	movq	%rax, %rcx
               	shrq	$0x1b, %rcx
               	xorq	%rcx, %rax
               	movq	%rax, <rip> # <addr>
               	movabsq	$-0x61c8864680b583eb, %r11 # imm = 0x9E3779B97F4A7C15
               	imulq	%r11, %rax
               	movq	%rax, %rcx
               	shrq	$0x3c, %rcx
               	cmpl	$0x5, %ecx
               	jae	<addr>
               	leaq	<rip>, %rsi # <addr>
               	shrq	$0x20, %rax
               	movq	%rax, %rcx
               	shrq	$0x2, %rcx
               	imulq	$0x55555556, %rcx, %rcx # imm = 0x55555556
               	shrq	$0x20, %rcx
               	imulq	$0xc, %rcx, %rcx
               	subq	%rcx, %rax
               	movl	(%rsi,%rax,4), %eax
               	movl	%eax, %ecx
               	andl	$0x7f800000, %ecx       # imm = 0x7F800000
               	cmpl	$0x7f800000, %ecx       # imm = 0x7F800000
               	jne	<addr>
               	testl	$0x7fffff, %eax         # imm = 0x7FFFFF
               	je	<addr>
               	orl	$0x400000, %eax         # imm = 0x400000
               	movl	%eax, 0x18(%rsp)
               	vmovss	0x18(%rsp), %xmm1
               	movq	<rip>, %rax # <addr>
               	movq	%rax, %rcx
               	shrq	$0xc, %rcx
               	xorq	%rcx, %rax
               	movq	%rax, %rcx
               	shlq	$0x19, %rcx
               	xorq	%rcx, %rax
               	movq	%rax, %rcx
               	shrq	$0x1b, %rcx
               	xorq	%rcx, %rax
               	movq	%rax, <rip> # <addr>
               	movabsq	$-0x61c8864680b583eb, %r11 # imm = 0x9E3779B97F4A7C15
               	imulq	%r11, %rax
               	movq	%rax, %rcx
               	shrq	$0x3c, %rcx
               	cmpl	$0x5, %ecx
               	jae	<addr>
               	leaq	<rip>, %rdi # <addr>
               	shrq	$0x20, %rax
               	movq	%rax, %rcx
               	shrq	$0x2, %rcx
               	imulq	$0x55555556, %rcx, %rcx # imm = 0x55555556
               	shrq	$0x20, %rcx
               	imulq	$0xc, %rcx, %rcx
               	subq	%rcx, %rax
               	movl	(%rdi,%rax,4), %eax
               	movl	%eax, %ecx
               	andl	$0x7f800000, %ecx       # imm = 0x7F800000
               	cmpl	$0x7f800000, %ecx       # imm = 0x7F800000
               	jne	<addr>
               	testl	$0x7fffff, %eax         # imm = 0x7FFFFF
               	je	<addr>
               	orl	$0x400000, %eax         # imm = 0x400000
               	movl	%eax, 0x18(%rsp)
               	vmovss	0x18(%rsp), %xmm2
               	vinsertps	$0x10, %xmm2, %xmm0, %xmm0 # xmm0 = xmm0[0],xmm2[0],xmm0[2,3]
               	movq	<rip>, %rax # <addr>
               	movq	%rax, %rcx
               	shrq	$0xc, %rcx
               	xorq	%rcx, %rax
               	movq	%rax, %rcx
               	shlq	$0x19, %rcx
               	xorq	%rcx, %rax
               	movq	%rax, %rcx
               	shrq	$0x1b, %rcx
               	xorq	%rcx, %rax
               	movq	%rax, <rip> # <addr>
               	movabsq	$-0x61c8864680b583eb, %r11 # imm = 0x9E3779B97F4A7C15
               	imulq	%r11, %rax
               	movq	%rax, %rcx
               	shrq	$0x3c, %rcx
               	cmpl	$0x5, %ecx
               	jae	<addr>
               	leaq	<rip>, %rdi # <addr>
               	shrq	$0x20, %rax
               	movq	%rax, %rcx
               	shrq	$0x2, %rcx
               	imulq	$0x55555556, %rcx, %rcx # imm = 0x55555556
               	shrq	$0x20, %rcx
               	imulq	$0xc, %rcx, %rcx
               	subq	%rcx, %rax
               	movl	(%rdi,%rax,4), %eax
               	movl	%eax, %ecx
               	andl	$0x7f800000, %ecx       # imm = 0x7F800000
               	cmpl	$0x7f800000, %ecx       # imm = 0x7F800000
               	jne	<addr>
               	testl	$0x7fffff, %eax         # imm = 0x7FFFFF
               	je	<addr>
               	orl	$0x400000, %eax         # imm = 0x400000
               	movl	%eax, 0x18(%rsp)
               	vmovss	0x18(%rsp), %xmm2
               	vinsertps	$0x10, %xmm2, %xmm1, %xmm1 # xmm1 = xmm1[0],xmm2[0],xmm1[2,3]
               	movq	<rip>, %rax # <addr>
               	movq	%rax, %rcx
               	shrq	$0xc, %rcx
               	xorq	%rcx, %rax
               	movq	%rax, %rcx
               	shlq	$0x19, %rcx
               	xorq	%rcx, %rax
               	movq	%rax, %rcx
               	shrq	$0x1b, %rcx
               	xorq	%rcx, %rax
               	movq	%rax, <rip> # <addr>
               	movabsq	$-0x61c8864680b583eb, %r11 # imm = 0x9E3779B97F4A7C15
               	imulq	%r11, %rax
               	movq	%rax, %rcx
               	shrq	$0x3c, %rcx
               	cmpl	$0x5, %ecx
               	jae	<addr>
               	leaq	<rip>, %rdi # <addr>
               	shrq	$0x20, %rax
               	movq	%rax, %rcx
               	shrq	$0x2, %rcx
               	imulq	$0x55555556, %rcx, %rcx # imm = 0x55555556
               	shrq	$0x20, %rcx
               	imulq	$0xc, %rcx, %rcx
               	subq	%rcx, %rax
               	movl	(%rdi,%rax,4), %eax
               	movl	%eax, %ecx
               	andl	$0x7f800000, %ecx       # imm = 0x7F800000
               	cmpl	$0x7f800000, %ecx       # imm = 0x7F800000
               	jne	<addr>
               	testl	$0x7fffff, %eax         # imm = 0x7FFFFF
               	je	<addr>
               	orl	$0x400000, %eax         # imm = 0x400000
               	movl	%eax, 0x18(%rsp)
               	vmovss	0x18(%rsp), %xmm2
               	vinsertps	$0x20, %xmm2, %xmm0, %xmm0 # xmm0 = xmm0[0,1],xmm2[0],xmm0[3]
               	movq	<rip>, %rax # <addr>
               	movq	%rax, %rcx
               	shrq	$0xc, %rcx
               	xorq	%rcx, %rax
               	movq	%rax, %rcx
               	shlq	$0x19, %rcx
               	xorq	%rcx, %rax
               	movq	%rax, %rcx
               	shrq	$0x1b, %rcx
               	xorq	%rcx, %rax
               	movq	%rax, <rip> # <addr>
               	movabsq	$-0x61c8864680b583eb, %r11 # imm = 0x9E3779B97F4A7C15
               	imulq	%r11, %rax
               	movq	%rax, %rcx
               	shrq	$0x3c, %rcx
               	cmpl	$0x5, %ecx
               	jae	<addr>
               	leaq	<rip>, %rdi # <addr>
               	shrq	$0x20, %rax
               	movq	%rax, %rcx
               	shrq	$0x2, %rcx
               	imulq	$0x55555556, %rcx, %rcx # imm = 0x55555556
               	shrq	$0x20, %rcx
               	imulq	$0xc, %rcx, %rcx
               	subq	%rcx, %rax
               	movl	(%rdi,%rax,4), %eax
               	movl	%eax, %ecx
               	andl	$0x7f800000, %ecx       # imm = 0x7F800000
               	cmpl	$0x7f800000, %ecx       # imm = 0x7F800000
               	jne	<addr>
               	testl	$0x7fffff, %eax         # imm = 0x7FFFFF
               	je	<addr>
               	orl	$0x400000, %eax         # imm = 0x400000
               	movl	%eax, 0x18(%rsp)
               	vmovss	0x18(%rsp), %xmm2
               	vinsertps	$0x20, %xmm2, %xmm1, %xmm1 # xmm1 = xmm1[0,1],xmm2[0],xmm1[3]
               	movq	<rip>, %rax # <addr>
               	movq	%rax, %rcx
               	shrq	$0xc, %rcx
               	xorq	%rcx, %rax
               	movq	%rax, %rcx
               	shlq	$0x19, %rcx
               	xorq	%rcx, %rax
               	movq	%rax, %rcx
               	shrq	$0x1b, %rcx
               	xorq	%rcx, %rax
               	movq	%rax, <rip> # <addr>
               	movabsq	$-0x61c8864680b583eb, %r11 # imm = 0x9E3779B97F4A7C15
               	imulq	%r11, %rax
               	movq	%rax, %rcx
               	shrq	$0x3c, %rcx
               	cmpl	$0x5, %ecx
               	jae	<addr>
               	leaq	<rip>, %rdi # <addr>
               	shrq	$0x20, %rax
               	movq	%rax, %rcx
               	shrq	$0x2, %rcx
               	imulq	$0x55555556, %rcx, %rcx # imm = 0x55555556
               	shrq	$0x20, %rcx
               	imulq	$0xc, %rcx, %rcx
               	subq	%rcx, %rax
               	movl	(%rdi,%rax,4), %eax
               	movl	%eax, %ecx
               	andl	$0x7f800000, %ecx       # imm = 0x7F800000
               	cmpl	$0x7f800000, %ecx       # imm = 0x7F800000
               	jne	<addr>
               	testl	$0x7fffff, %eax         # imm = 0x7FFFFF
               	je	<addr>
               	orl	$0x400000, %eax         # imm = 0x400000
               	movl	%eax, 0x18(%rsp)
               	vmovss	0x18(%rsp), %xmm2
               	vinsertps	$0x30, %xmm2, %xmm0, %xmm0 # xmm0 = xmm0[0,1,2],xmm2[0]
               	movq	<rip>, %rax # <addr>
               	movq	%rax, %rcx
               	shrq	$0xc, %rcx
               	xorq	%rcx, %rax
               	movq	%rax, %rcx
               	shlq	$0x19, %rcx
               	xorq	%rcx, %rax
               	movq	%rax, %rcx
               	shrq	$0x1b, %rcx
               	xorq	%rcx, %rax
               	movq	%rax, <rip> # <addr>
               	movabsq	$-0x61c8864680b583eb, %r11 # imm = 0x9E3779B97F4A7C15
               	imulq	%r11, %rax
               	movq	%rax, %rcx
               	shrq	$0x3c, %rcx
               	cmpl	$0x5, %ecx
               	jae	<addr>
               	leaq	<rip>, %rdx # <addr>
               	shrq	$0x20, %rax
               	movq	%rax, %rcx
               	shrq	$0x2, %rcx
               	imulq	$0x55555556, %rcx, %rcx # imm = 0x55555556
               	shrq	$0x20, %rcx
               	imulq	$0xc, %rcx, %rcx
               	subq	%rcx, %rax
               	movl	(%rdx,%rax,4), %eax
               	movl	%eax, %ecx
               	andl	$0x7f800000, %ecx       # imm = 0x7F800000
               	cmpl	$0x7f800000, %ecx       # imm = 0x7F800000
               	jne	<addr>
               	testl	$0x7fffff, %eax         # imm = 0x7FFFFF
               	je	<addr>
               	orl	$0x400000, %eax         # imm = 0x400000
               	movl	%eax, 0x18(%rsp)
               	vmovss	0x18(%rsp), %xmm2
               	vinsertps	$0x30, %xmm2, %xmm1, %xmm1 # xmm1 = xmm1[0,1,2],xmm2[0]
               	movq	<rip>, %rax # <addr>
               	movq	%rax, %rcx
               	shrq	$0xc, %rcx
               	xorq	%rcx, %rax
               	movq	%rax, %rcx
               	shlq	$0x19, %rcx
               	xorq	%rcx, %rax
               	movq	%rax, %rcx
               	shrq	$0x1b, %rcx
               	xorq	%rcx, %rax
               	movq	%rax, <rip> # <addr>
               	movabsq	$-0x61c8864680b583eb, %r11 # imm = 0x9E3779B97F4A7C15
               	imulq	%r11, %rax
               	movq	%rax, %rcx
               	shrq	$0x3c, %rcx
               	cmpl	$0x5, %ecx
               	jae	<addr>
               	leaq	<rip>, %rdx # <addr>
               	shrq	$0x20, %rax
               	movq	%rax, %rcx
               	shrq	$0x2, %rcx
               	imulq	$0x55555556, %rcx, %rcx # imm = 0x55555556
               	shrq	$0x20, %rcx
               	imulq	$0xc, %rcx, %rcx
               	subq	%rcx, %rax
               	movl	(%rdx,%rax,4), %eax
               	movl	%eax, %ecx
               	andl	$0x7f800000, %ecx       # imm = 0x7F800000
               	cmpl	$0x7f800000, %ecx       # imm = 0x7F800000
               	jne	<addr>
               	testl	$0x7fffff, %eax         # imm = 0x7FFFFF
               	je	<addr>
               	orl	$0x400000, %eax         # imm = 0x400000
               	movl	%eax, 0x18(%rsp)
               	vmovss	0x18(%rsp), %xmm2
               	movq	<rip>, %rax # <addr>
               	movq	%rax, %rcx
               	shrq	$0xc, %rcx
               	xorq	%rcx, %rax
               	movq	%rax, %rcx
               	shlq	$0x19, %rcx
               	xorq	%rcx, %rax
               	movq	%rax, %rcx
               	shrq	$0x1b, %rcx
               	xorq	%rcx, %rax
               	movq	%rax, <rip> # <addr>
               	movabsq	$-0x61c8864680b583eb, %r11 # imm = 0x9E3779B97F4A7C15
               	imulq	%r11, %rax
               	movq	%rax, %rcx
               	shrq	$0x3c, %rcx
               	cmpl	$0x5, %ecx
               	jae	<addr>
               	leaq	<rip>, %rdx # <addr>
               	shrq	$0x20, %rax
               	movq	%rax, %rcx
               	shrq	$0x2, %rcx
               	imulq	$0x55555556, %rcx, %rcx # imm = 0x55555556
               	shrq	$0x20, %rcx
               	imulq	$0xc, %rcx, %rcx
               	subq	%rcx, %rax
               	movl	(%rdx,%rax,4), %eax
               	movl	%eax, %ecx
               	andl	$0x7f800000, %ecx       # imm = 0x7F800000
               	cmpl	$0x7f800000, %ecx       # imm = 0x7F800000
               	jne	<addr>
               	testl	$0x7fffff, %eax         # imm = 0x7FFFFF
               	je	<addr>
               	orl	$0x400000, %eax         # imm = 0x400000
               	movl	%eax, 0x18(%rsp)
               	vmovss	0x18(%rsp), %xmm3
               	movq	<rip>, %rax # <addr>
               	movq	%rax, %rcx
               	shrq	$0xc, %rcx
               	xorq	%rcx, %rax
               	movq	%rax, %rcx
               	shlq	$0x19, %rcx
               	xorq	%rcx, %rax
               	movq	%rax, %rcx
               	shrq	$0x1b, %rcx
               	xorq	%rcx, %rax
               	movq	%rax, <rip> # <addr>
               	movabsq	$-0x61c8864680b583eb, %r11 # imm = 0x9E3779B97F4A7C15
               	imulq	%r11, %rax
               	movq	%rax, %rcx
               	shrq	$0x3c, %rcx
               	cmpl	$0x5, %ecx
               	jae	<addr>
               	leaq	<rip>, %rdx # <addr>
               	shrq	$0x20, %rax
               	movq	%rax, %rcx
               	shrq	$0x2, %rcx
               	imulq	$0x55555556, %rcx, %rcx # imm = 0x55555556
               	shrq	$0x20, %rcx
               	imulq	$0xc, %rcx, %rcx
               	subq	%rcx, %rax
               	movl	(%rdx,%rax,4), %eax
               	movl	%eax, %ecx
               	andl	$0x7f800000, %ecx       # imm = 0x7F800000
               	cmpl	$0x7f800000, %ecx       # imm = 0x7F800000
               	jne	<addr>
               	testl	$0x7fffff, %eax         # imm = 0x7FFFFF
               	je	<addr>
               	orl	$0x400000, %eax         # imm = 0x400000
               	movl	%eax, 0x18(%rsp)
               	vmovss	0x18(%rsp), %xmm4
               	vinsertps	$0x10, %xmm4, %xmm2, %xmm2 # xmm2 = xmm2[0],xmm4[0],xmm2[2,3]
               	movq	<rip>, %rax # <addr>
               	movq	%rax, %rcx
               	shrq	$0xc, %rcx
               	xorq	%rcx, %rax
               	movq	%rax, %rcx
               	shlq	$0x19, %rcx
               	xorq	%rcx, %rax
               	movq	%rax, %rcx
               	shrq	$0x1b, %rcx
               	xorq	%rcx, %rax
               	movq	%rax, <rip> # <addr>
               	movabsq	$-0x61c8864680b583eb, %r11 # imm = 0x9E3779B97F4A7C15
               	imulq	%r11, %rax
               	movq	%rax, %rcx
               	shrq	$0x3c, %rcx
               	cmpl	$0x5, %ecx
               	jae	<addr>
               	leaq	<rip>, %rdx # <addr>
               	shrq	$0x20, %rax
               	movq	%rax, %rcx
               	shrq	$0x2, %rcx
               	imulq	$0x55555556, %rcx, %rcx # imm = 0x55555556
               	shrq	$0x20, %rcx
               	imulq	$0xc, %rcx, %rcx
               	subq	%rcx, %rax
               	movl	(%rdx,%rax,4), %eax
               	movl	%eax, %ecx
               	andl	$0x7f800000, %ecx       # imm = 0x7F800000
               	cmpl	$0x7f800000, %ecx       # imm = 0x7F800000
               	jne	<addr>
               	testl	$0x7fffff, %eax         # imm = 0x7FFFFF
               	je	<addr>
               	orl	$0x400000, %eax         # imm = 0x400000
               	movl	%eax, 0x18(%rsp)
               	vmovss	0x18(%rsp), %xmm4
               	vinsertps	$0x10, %xmm4, %xmm3, %xmm3 # xmm3 = xmm3[0],xmm4[0],xmm3[2,3]
               	movq	<rip>, %rax # <addr>
               	movq	%rax, %rcx
               	shrq	$0xc, %rcx
               	xorq	%rcx, %rax
               	movq	%rax, %rcx
               	shlq	$0x19, %rcx
               	xorq	%rcx, %rax
               	movq	%rax, %rcx
               	shrq	$0x1b, %rcx
               	xorq	%rcx, %rax
               	movq	%rax, <rip> # <addr>
               	movabsq	$-0x61c8864680b583eb, %r11 # imm = 0x9E3779B97F4A7C15
               	imulq	%r11, %rax
               	movq	%rax, %rcx
               	shrq	$0x3c, %rcx
               	cmpl	$0x5, %ecx
               	jae	<addr>
               	leaq	<rip>, %rdx # <addr>
               	shrq	$0x20, %rax
               	movq	%rax, %rcx
               	shrq	$0x2, %rcx
               	imulq	$0x55555556, %rcx, %rcx # imm = 0x55555556
               	shrq	$0x20, %rcx
               	imulq	$0xc, %rcx, %rcx
               	subq	%rcx, %rax
               	movl	(%rdx,%rax,4), %eax
               	movl	%eax, %ecx
               	andl	$0x7f800000, %ecx       # imm = 0x7F800000
               	cmpl	$0x7f800000, %ecx       # imm = 0x7F800000
               	jne	<addr>
               	testl	$0x7fffff, %eax         # imm = 0x7FFFFF
               	je	<addr>
               	orl	$0x400000, %eax         # imm = 0x400000
               	movl	%eax, 0x18(%rsp)
               	vmovss	0x18(%rsp), %xmm4
               	vinsertps	$0x20, %xmm4, %xmm2, %xmm2 # xmm2 = xmm2[0,1],xmm4[0],xmm2[3]
               	movq	<rip>, %rax # <addr>
               	movq	%rax, %rcx
               	shrq	$0xc, %rcx
               	xorq	%rcx, %rax
               	movq	%rax, %rcx
               	shlq	$0x19, %rcx
               	xorq	%rcx, %rax
               	movq	%rax, %rcx
               	shrq	$0x1b, %rcx
               	xorq	%rcx, %rax
               	movq	%rax, <rip> # <addr>
               	movabsq	$-0x61c8864680b583eb, %r11 # imm = 0x9E3779B97F4A7C15
               	imulq	%r11, %rax
               	movq	%rax, %rcx
               	shrq	$0x3c, %rcx
               	cmpl	$0x5, %ecx
               	jae	<addr>
               	leaq	<rip>, %rdx # <addr>
               	shrq	$0x20, %rax
               	movq	%rax, %rcx
               	shrq	$0x2, %rcx
               	imulq	$0x55555556, %rcx, %rcx # imm = 0x55555556
               	shrq	$0x20, %rcx
               	imulq	$0xc, %rcx, %rcx
               	subq	%rcx, %rax
               	movl	(%rdx,%rax,4), %eax
               	movl	%eax, %ecx
               	andl	$0x7f800000, %ecx       # imm = 0x7F800000
               	cmpl	$0x7f800000, %ecx       # imm = 0x7F800000
               	jne	<addr>
               	testl	$0x7fffff, %eax         # imm = 0x7FFFFF
               	je	<addr>
               	orl	$0x400000, %eax         # imm = 0x400000
               	movl	%eax, 0x18(%rsp)
               	vmovss	0x18(%rsp), %xmm4
               	vinsertps	$0x20, %xmm4, %xmm3, %xmm3 # xmm3 = xmm3[0,1],xmm4[0],xmm3[3]
               	movq	<rip>, %rax # <addr>
               	movq	%rax, %rcx
               	shrq	$0xc, %rcx
               	xorq	%rcx, %rax
               	movq	%rax, %rcx
               	shlq	$0x19, %rcx
               	xorq	%rcx, %rax
               	movq	%rax, %rcx
               	shrq	$0x1b, %rcx
               	xorq	%rcx, %rax
               	movq	%rax, <rip> # <addr>
               	movabsq	$-0x61c8864680b583eb, %r11 # imm = 0x9E3779B97F4A7C15
               	imulq	%r11, %rax
               	movq	%rax, %rcx
               	shrq	$0x3c, %rcx
               	cmpl	$0x5, %ecx
               	jae	<addr>
               	leaq	<rip>, %rdx # <addr>
               	shrq	$0x20, %rax
               	movq	%rax, %rcx
               	shrq	$0x2, %rcx
               	imulq	$0x55555556, %rcx, %rcx # imm = 0x55555556
               	shrq	$0x20, %rcx
               	imulq	$0xc, %rcx, %rcx
               	subq	%rcx, %rax
               	movl	(%rdx,%rax,4), %eax
               	movl	%eax, %ecx
               	andl	$0x7f800000, %ecx       # imm = 0x7F800000
               	cmpl	$0x7f800000, %ecx       # imm = 0x7F800000
               	jne	<addr>
               	testl	$0x7fffff, %eax         # imm = 0x7FFFFF
               	je	<addr>
               	orl	$0x400000, %eax         # imm = 0x400000
               	movl	%eax, 0x18(%rsp)
               	vmovss	0x18(%rsp), %xmm4
               	vinsertps	$0x30, %xmm4, %xmm2, %xmm2 # xmm2 = xmm2[0,1,2],xmm4[0]
               	vinserti128	$0x1, %xmm2, %ymm0, %ymm0
               	movq	<rip>, %rax # <addr>
               	movq	%rax, %rcx
               	shrq	$0xc, %rcx
               	xorq	%rcx, %rax
               	movq	%rax, %rcx
               	shlq	$0x19, %rcx
               	xorq	%rcx, %rax
               	movq	%rax, %rcx
               	shrq	$0x1b, %rcx
               	xorq	%rcx, %rax
               	movq	%rax, <rip> # <addr>
               	movabsq	$-0x61c8864680b583eb, %r11 # imm = 0x9E3779B97F4A7C15
               	imulq	%r11, %rax
               	movq	%rax, %rcx
               	shrq	$0x3c, %rcx
               	cmpl	$0x5, %ecx
               	jae	<addr>
               	leaq	<rip>, %rdx # <addr>
               	shrq	$0x20, %rax
               	movq	%rax, %rcx
               	shrq	$0x2, %rcx
               	imulq	$0x55555556, %rcx, %rcx # imm = 0x55555556
               	shrq	$0x20, %rcx
               	imulq	$0xc, %rcx, %rcx
               	subq	%rcx, %rax
               	movl	(%rdx,%rax,4), %eax
               	movl	%eax, %ecx
               	andl	$0x7f800000, %ecx       # imm = 0x7F800000
               	cmpl	$0x7f800000, %ecx       # imm = 0x7F800000
               	jne	<addr>
               	testl	$0x7fffff, %eax         # imm = 0x7FFFFF
               	je	<addr>
               	orl	$0x400000, %eax         # imm = 0x400000
               	movl	%eax, 0x18(%rsp)
               	vmovss	0x18(%rsp), %xmm2
               	vinsertps	$0x30, %xmm2, %xmm3, %xmm2 # xmm2 = xmm3[0,1,2],xmm2[0]
               	vinserti128	$0x1, %xmm2, %ymm1, %ymm1
               	movq	<rip>, %rax # <addr>
               	movq	%rax, %rcx
               	shrq	$0xc, %rcx
               	xorq	%rcx, %rax
               	movq	%rax, %rcx
               	shlq	$0x19, %rcx
               	xorq	%rcx, %rax
               	movq	%rax, %rcx
               	shrq	$0x1b, %rcx
               	xorq	%rcx, %rax
               	movq	%rax, <rip> # <addr>
               	movabsq	$-0x61c8864680b583eb, %rcx # imm = 0x9E3779B97F4A7C15
               	imulq	%rax, %rcx
               	movq	%rcx, %rdx
               	shrq	$0x3c, %rdx
               	cmpl	$0x5, %edx
               	jae	<addr>
               	leaq	<rip>, %rdx # <addr>
               	shrq	$0x20, %rcx
               	movl	$0xba2e8ba3, %eax       # imm = 0xBA2E8BA3
               	imulq	%rcx, %rax
               	shrq	$0x23, %rax
               	imulq	$0xb, %rax, %rax
               	subq	%rax, %rcx
               	movq	(%rdx,%rcx,8), %rax
               	movabsq	$0x7ff0000000000000, %rcx # imm = 0x7FF0000000000000
               	andq	%rax, %rcx
               	movabsq	$0x7ff0000000000000, %r11 # imm = 0x7FF0000000000000
               	cmpq	%r11, %rcx
               	jne	<addr>
               	movabsq	$0xfffffffffffff, %rcx  # imm = 0xFFFFFFFFFFFFF
               	andq	%rax, %rcx
               	testq	%rcx, %rcx
               	je	<addr>
               	movabsq	$0x8000000000000, %r11  # imm = 0x8000000000000
               	orq	%r11, %rax
               	vmovq	%rax, %xmm2
               	movq	<rip>, %rax # <addr>
               	movq	%rax, %rcx
               	shrq	$0xc, %rcx
               	xorq	%rcx, %rax
               	movq	%rax, %rcx
               	shlq	$0x19, %rcx
               	xorq	%rcx, %rax
               	movq	%rax, %rcx
               	shrq	$0x1b, %rcx
               	xorq	%rcx, %rax
               	movq	%rax, <rip> # <addr>
               	movabsq	$-0x61c8864680b583eb, %rcx # imm = 0x9E3779B97F4A7C15
               	imulq	%rax, %rcx
               	movq	%rcx, %rsi
               	shrq	$0x3c, %rsi
               	cmpl	$0x5, %esi
               	jae	<addr>
               	leaq	<rip>, %rsi # <addr>
               	shrq	$0x20, %rcx
               	movl	$0xba2e8ba3, %eax       # imm = 0xBA2E8BA3
               	imulq	%rcx, %rax
               	shrq	$0x23, %rax
               	imulq	$0xb, %rax, %rax
               	subq	%rax, %rcx
               	movq	(%rsi,%rcx,8), %rax
               	movabsq	$0x7ff0000000000000, %rcx # imm = 0x7FF0000000000000
               	andq	%rax, %rcx
               	movabsq	$0x7ff0000000000000, %r11 # imm = 0x7FF0000000000000
               	cmpq	%r11, %rcx
               	jne	<addr>
               	movabsq	$0xfffffffffffff, %rcx  # imm = 0xFFFFFFFFFFFFF
               	andq	%rax, %rcx
               	testq	%rcx, %rcx
               	je	<addr>
               	movabsq	$0x8000000000000, %r11  # imm = 0x8000000000000
               	orq	%r11, %rax
               	vmovq	%rax, %xmm3
               	movq	<rip>, %rax # <addr>
               	movq	%rax, %rcx
               	shrq	$0xc, %rcx
               	xorq	%rcx, %rax
               	movq	%rax, %rcx
               	shlq	$0x19, %rcx
               	xorq	%rcx, %rax
               	movq	%rax, %rcx
               	shrq	$0x1b, %rcx
               	xorq	%rcx, %rax
               	movq	%rax, <rip> # <addr>
               	movabsq	$-0x61c8864680b583eb, %rcx # imm = 0x9E3779B97F4A7C15
               	imulq	%rax, %rcx
               	movq	%rcx, %rdi
               	shrq	$0x3c, %rdi
               	cmpl	$0x5, %edi
               	jae	<addr>
               	leaq	<rip>, %rdi # <addr>
               	shrq	$0x20, %rcx
               	movl	$0xba2e8ba3, %eax       # imm = 0xBA2E8BA3
               	imulq	%rcx, %rax
               	shrq	$0x23, %rax
               	imulq	$0xb, %rax, %rax
               	subq	%rax, %rcx
               	movq	(%rdi,%rcx,8), %rax
               	movabsq	$0x7ff0000000000000, %rcx # imm = 0x7FF0000000000000
               	andq	%rax, %rcx
               	movabsq	$0x7ff0000000000000, %r11 # imm = 0x7FF0000000000000
               	cmpq	%r11, %rcx
               	jne	<addr>
               	movabsq	$0xfffffffffffff, %rcx  # imm = 0xFFFFFFFFFFFFF
               	andq	%rax, %rcx
               	testq	%rcx, %rcx
               	je	<addr>
               	movabsq	$0x8000000000000, %r11  # imm = 0x8000000000000
               	orq	%r11, %rax
               	vmovq	%rax, %xmm4
               	vunpcklpd	%xmm4, %xmm2, %xmm2 # xmm2 = xmm2[0],xmm4[0]
               	movq	<rip>, %rax # <addr>
               	movq	%rax, %rcx
               	shrq	$0xc, %rcx
               	xorq	%rcx, %rax
               	movq	%rax, %rcx
               	shlq	$0x19, %rcx
               	xorq	%rcx, %rax
               	movq	%rax, %rcx
               	shrq	$0x1b, %rcx
               	xorq	%rcx, %rax
               	movq	%rax, <rip> # <addr>
               	movabsq	$-0x61c8864680b583eb, %rcx # imm = 0x9E3779B97F4A7C15
               	imulq	%rax, %rcx
               	movq	%rcx, %rdx
               	shrq	$0x3c, %rdx
               	cmpl	$0x5, %edx
               	jae	<addr>
               	leaq	<rip>, %rdx # <addr>
               	shrq	$0x20, %rcx
               	movl	$0xba2e8ba3, %eax       # imm = 0xBA2E8BA3
               	imulq	%rcx, %rax
               	shrq	$0x23, %rax
               	imulq	$0xb, %rax, %rax
               	subq	%rax, %rcx
               	movq	(%rdx,%rcx,8), %rax
               	movabsq	$0x7ff0000000000000, %rcx # imm = 0x7FF0000000000000
               	andq	%rax, %rcx
               	movabsq	$0x7ff0000000000000, %r11 # imm = 0x7FF0000000000000
               	cmpq	%r11, %rcx
               	jne	<addr>
               	movabsq	$0xfffffffffffff, %rcx  # imm = 0xFFFFFFFFFFFFF
               	andq	%rax, %rcx
               	testq	%rcx, %rcx
               	je	<addr>
               	movabsq	$0x8000000000000, %r11  # imm = 0x8000000000000
               	orq	%r11, %rax
               	vmovq	%rax, %xmm4
               	vunpcklpd	%xmm4, %xmm3, %xmm3 # xmm3 = xmm3[0],xmm4[0]
               	movq	<rip>, %rax # <addr>
               	movq	%rax, %rcx
               	shrq	$0xc, %rcx
               	xorq	%rcx, %rax
               	movq	%rax, %rcx
               	shlq	$0x19, %rcx
               	xorq	%rcx, %rax
               	movq	%rax, %rcx
               	shrq	$0x1b, %rcx
               	xorq	%rcx, %rax
               	movq	%rax, <rip> # <addr>
               	movabsq	$-0x61c8864680b583eb, %rcx # imm = 0x9E3779B97F4A7C15
               	imulq	%rax, %rcx
               	movq	%rcx, %rdx
               	shrq	$0x3c, %rdx
               	cmpl	$0x5, %edx
               	jae	<addr>
               	leaq	<rip>, %rdx # <addr>
               	shrq	$0x20, %rcx
               	movl	$0xba2e8ba3, %eax       # imm = 0xBA2E8BA3
               	imulq	%rcx, %rax
               	shrq	$0x23, %rax
               	imulq	$0xb, %rax, %rax
               	subq	%rax, %rcx
               	movq	(%rdx,%rcx,8), %rax
               	movabsq	$0x7ff0000000000000, %rcx # imm = 0x7FF0000000000000
               	andq	%rax, %rcx
               	movabsq	$0x7ff0000000000000, %r11 # imm = 0x7FF0000000000000
               	cmpq	%r11, %rcx
               	jne	<addr>
               	movabsq	$0xfffffffffffff, %rcx  # imm = 0xFFFFFFFFFFFFF
               	andq	%rax, %rcx
               	testq	%rcx, %rcx
               	je	<addr>
               	movabsq	$0x8000000000000, %r11  # imm = 0x8000000000000
               	orq	%r11, %rax
               	vmovq	%rax, %xmm4
               	movq	<rip>, %rax # <addr>
               	movq	%rax, %rcx
               	shrq	$0xc, %rcx
               	xorq	%rcx, %rax
               	movq	%rax, %rcx
               	shlq	$0x19, %rcx
               	xorq	%rcx, %rax
               	movq	%rax, %rcx
               	shrq	$0x1b, %rcx
               	xorq	%rcx, %rax
               	movq	%rax, <rip> # <addr>
               	movabsq	$-0x61c8864680b583eb, %rcx # imm = 0x9E3779B97F4A7C15
               	imulq	%rax, %rcx
               	movq	%rcx, %rdx
               	shrq	$0x3c, %rdx
               	cmpl	$0x5, %edx
               	jae	<addr>
               	leaq	<rip>, %rdx # <addr>
               	shrq	$0x20, %rcx
               	movl	$0xba2e8ba3, %eax       # imm = 0xBA2E8BA3
               	imulq	%rcx, %rax
               	shrq	$0x23, %rax
               	imulq	$0xb, %rax, %rax
               	subq	%rax, %rcx
               	movq	(%rdx,%rcx,8), %rax
               	movabsq	$0x7ff0000000000000, %rcx # imm = 0x7FF0000000000000
               	andq	%rax, %rcx
               	movabsq	$0x7ff0000000000000, %r11 # imm = 0x7FF0000000000000
               	cmpq	%r11, %rcx
               	jne	<addr>
               	movabsq	$0xfffffffffffff, %rcx  # imm = 0xFFFFFFFFFFFFF
               	andq	%rax, %rcx
               	testq	%rcx, %rcx
               	je	<addr>
               	movabsq	$0x8000000000000, %r11  # imm = 0x8000000000000
               	orq	%r11, %rax
               	vmovq	%rax, %xmm5
               	movq	<rip>, %rax # <addr>
               	movq	%rax, %rcx
               	shrq	$0xc, %rcx
               	xorq	%rcx, %rax
               	movq	%rax, %rcx
               	shlq	$0x19, %rcx
               	xorq	%rcx, %rax
               	movq	%rax, %rcx
               	shrq	$0x1b, %rcx
               	xorq	%rcx, %rax
               	movq	%rax, <rip> # <addr>
               	movabsq	$-0x61c8864680b583eb, %rcx # imm = 0x9E3779B97F4A7C15
               	imulq	%rax, %rcx
               	movq	%rcx, %rdx
               	shrq	$0x3c, %rdx
               	cmpl	$0x5, %edx
               	jae	<addr>
               	leaq	<rip>, %rdx # <addr>
               	shrq	$0x20, %rcx
               	movl	$0xba2e8ba3, %eax       # imm = 0xBA2E8BA3
               	imulq	%rcx, %rax
               	shrq	$0x23, %rax
               	imulq	$0xb, %rax, %rax
               	subq	%rax, %rcx
               	movq	(%rdx,%rcx,8), %rax
               	movabsq	$0x7ff0000000000000, %rcx # imm = 0x7FF0000000000000
               	andq	%rax, %rcx
               	movabsq	$0x7ff0000000000000, %r11 # imm = 0x7FF0000000000000
               	cmpq	%r11, %rcx
               	jne	<addr>
               	movabsq	$0xfffffffffffff, %rcx  # imm = 0xFFFFFFFFFFFFF
               	andq	%rax, %rcx
               	testq	%rcx, %rcx
               	je	<addr>
               	movabsq	$0x8000000000000, %r11  # imm = 0x8000000000000
               	orq	%r11, %rax
               	vmovq	%rax, %xmm6
               	vunpcklpd	%xmm6, %xmm4, %xmm4 # xmm4 = xmm4[0],xmm6[0]
               	vinserti128	$0x1, %xmm4, %ymm2, %ymm2
               	movq	<rip>, %rax # <addr>
               	movq	%rax, %rcx
               	shrq	$0xc, %rcx
               	xorq	%rcx, %rax
               	movq	%rax, %rcx
               	shlq	$0x19, %rcx
               	xorq	%rcx, %rax
               	movq	%rax, %rcx
               	shrq	$0x1b, %rcx
               	xorq	%rcx, %rax
               	movq	%rax, <rip> # <addr>
               	movabsq	$-0x61c8864680b583eb, %rcx # imm = 0x9E3779B97F4A7C15
               	imulq	%rax, %rcx
               	movq	%rcx, %rdx
               	shrq	$0x3c, %rdx
               	cmpl	$0x5, %edx
               	jae	<addr>
               	leaq	<rip>, %rdx # <addr>
               	shrq	$0x20, %rcx
               	movl	$0xba2e8ba3, %eax       # imm = 0xBA2E8BA3
               	imulq	%rcx, %rax
               	shrq	$0x23, %rax
               	imulq	$0xb, %rax, %rax
               	subq	%rax, %rcx
               	movq	(%rdx,%rcx,8), %rax
               	movabsq	$0x7ff0000000000000, %rcx # imm = 0x7FF0000000000000
               	andq	%rax, %rcx
               	movabsq	$0x7ff0000000000000, %r11 # imm = 0x7FF0000000000000
               	cmpq	%r11, %rcx
               	jne	<addr>
               	movabsq	$0xfffffffffffff, %rcx  # imm = 0xFFFFFFFFFFFFF
               	andq	%rax, %rcx
               	testq	%rcx, %rcx
               	je	<addr>
               	movabsq	$0x8000000000000, %r11  # imm = 0x8000000000000
               	orq	%r11, %rax
               	vmovq	%rax, %xmm4
               	vunpcklpd	%xmm4, %xmm5, %xmm4 # xmm4 = xmm5[0],xmm4[0]
               	vinserti128	$0x1, %xmm4, %ymm3, %ymm3
               	callq	<addr>
               	vzeroupper
               	movq	<rip>, %rax # <addr>
               	movq	%rax, %rcx
               	shrq	$0xc, %rcx
               	xorq	%rcx, %rax
               	movq	%rax, %rcx
               	shlq	$0x19, %rcx
               	xorq	%rcx, %rax
               	movq	%rax, %rcx
               	shrq	$0x1b, %rcx
               	xorq	%rcx, %rax
               	movq	%rax, <rip> # <addr>
               	movabsq	$-0x61c8864680b583eb, %r11 # imm = 0x9E3779B97F4A7C15
               	imulq	%r11, %rax
               	movq	%rax, %rcx
               	shrq	$0x3c, %rcx
               	cmpl	$0x5, %ecx
               	jae	<addr>
               	leaq	<rip>, %rdx # <addr>
               	shrq	$0x20, %rax
               	movl	$0xba2e8ba3, %ecx       # imm = 0xBA2E8BA3
               	imulq	%rax, %rcx
               	shrq	$0x23, %rcx
               	imulq	$0xb, %rcx, %rcx
               	subq	%rcx, %rax
               	movl	(%rdx,%rax,4), %eax
               	movl	%eax, %ecx
               	andl	$0x7f800000, %ecx       # imm = 0x7F800000
               	cmpl	$0x7f800000, %ecx       # imm = 0x7F800000
               	jne	<addr>
               	testl	$0x7fffff, %eax         # imm = 0x7FFFFF
               	je	<addr>
               	movl	$0x3f800000, %eax       # imm = 0x3F800000
               	movl	%eax, 0x18(%rsp)
               	vmovss	0x18(%rsp), %xmm0
               	movq	<rip>, %rax # <addr>
               	movq	%rax, %rcx
               	shrq	$0xc, %rcx
               	xorq	%rcx, %rax
               	movq	%rax, %rcx
               	shlq	$0x19, %rcx
               	xorq	%rcx, %rax
               	movq	%rax, %rcx
               	shrq	$0x1b, %rcx
               	xorq	%rcx, %rax
               	movq	%rax, <rip> # <addr>
               	movabsq	$-0x61c8864680b583eb, %r11 # imm = 0x9E3779B97F4A7C15
               	imulq	%r11, %rax
               	movq	%rax, %rcx
               	shrq	$0x3c, %rcx
               	cmpl	$0x5, %ecx
               	jae	<addr>
               	leaq	<rip>, %rsi # <addr>
               	shrq	$0x20, %rax
               	movl	$0xba2e8ba3, %ecx       # imm = 0xBA2E8BA3
               	imulq	%rax, %rcx
               	shrq	$0x23, %rcx
               	imulq	$0xb, %rcx, %rcx
               	subq	%rcx, %rax
               	movl	(%rsi,%rax,4), %eax
               	movl	%eax, %ecx
               	andl	$0x7f800000, %ecx       # imm = 0x7F800000
               	cmpl	$0x7f800000, %ecx       # imm = 0x7F800000
               	jne	<addr>
               	nopl	(%rax,%rax)
               	testl	$0x7fffff, %eax         # imm = 0x7FFFFF
               	je	<addr>
               	movl	$0x3f800000, %eax       # imm = 0x3F800000
               	movl	%eax, %cs:0x18(%rsp)
               	vmovss	0x18(%rsp), %xmm1
               	movq	<rip>, %rax # <addr>
               	movq	%rax, %rcx
               	shrq	$0xc, %rcx
               	xorq	%rcx, %rax
               	movq	%rax, %rcx
               	shlq	$0x19, %rcx
               	xorq	%rcx, %rax
               	movq	%rax, %rcx
               	shrq	$0x1b, %rcx
               	xorq	%rcx, %rax
               	movq	%rax, <rip> # <addr>
               	movabsq	$-0x61c8864680b583eb, %r11 # imm = 0x9E3779B97F4A7C15
               	imulq	%r11, %rax
               	movq	%rax, %rcx
               	shrq	$0x3c, %rcx
               	cmpl	$0x5, %ecx
               	jae	<addr>
               	leaq	<rip>, %rdi # <addr>
               	shrq	$0x20, %rax
               	movl	$0xba2e8ba3, %ecx       # imm = 0xBA2E8BA3
               	imulq	%rax, %rcx
               	shrq	$0x23, %rcx
               	imulq	$0xb, %rcx, %rcx
               	subq	%rcx, %rax
               	movl	(%rdi,%rax,4), %eax
               	movl	%eax, %ecx
               	andl	$0x7f800000, %ecx       # imm = 0x7F800000
               	cmpl	$0x7f800000, %ecx       # imm = 0x7F800000
               	jne	<addr>
               	nopl	(%rax,%rax)
               	testl	$0x7fffff, %eax         # imm = 0x7FFFFF
               	je	<addr>
               	movl	$0x3f800000, %eax       # imm = 0x3F800000
               	movl	%eax, %cs:0x18(%rsp)
               	vmovss	0x18(%rsp), %xmm2
               	movq	<rip>, %rax # <addr>
               	movq	%rax, %rcx
               	shrq	$0xc, %rcx
               	xorq	%rcx, %rax
               	movq	%rax, %rcx
               	shlq	$0x19, %rcx
               	xorq	%rcx, %rax
               	movq	%rax, %rcx
               	shrq	$0x1b, %rcx
               	xorq	%rcx, %rax
               	movq	%rax, <rip> # <addr>
               	movabsq	$-0x61c8864680b583eb, %r11 # imm = 0x9E3779B97F4A7C15
               	imulq	%r11, %rax
               	movq	%rax, %rcx
               	shrq	$0x3c, %rcx
               	cmpl	$0x5, %ecx
               	jae	<addr>
               	leaq	<rip>, %r8 # <addr>
               	shrq	$0x20, %rax
               	movl	$0xba2e8ba3, %ecx       # imm = 0xBA2E8BA3
               	imulq	%rax, %rcx
               	shrq	$0x23, %rcx
               	imulq	$0xb, %rcx, %rcx
               	subq	%rcx, %rax
               	movl	(%r8,%rax,4), %eax
               	movl	%eax, %ecx
               	andl	$0x7f800000, %ecx       # imm = 0x7F800000
               	cmpl	$0x7f800000, %ecx       # imm = 0x7F800000
               	jne	<addr>
               	nopl	(%rax)
               	testl	$0x7fffff, %eax         # imm = 0x7FFFFF
               	je	<addr>
               	movl	$0x3f800000, %eax       # imm = 0x3F800000
               	movl	%eax, 0x18(%rsp)
               	vmovss	0x18(%rsp), %xmm3
               	vinsertps	$0x10, %xmm3, %xmm0, %xmm0 # xmm0 = xmm0[0],xmm3[0],xmm0[2,3]
               	movq	<rip>, %rax # <addr>
               	movq	%rax, %rcx
               	shrq	$0xc, %rcx
               	xorq	%rcx, %rax
               	movq	%rax, %rcx
               	shlq	$0x19, %rcx
               	xorq	%rcx, %rax
               	movq	%rax, %rcx
               	shrq	$0x1b, %rcx
               	xorq	%rcx, %rax
               	movq	%rax, <rip> # <addr>
               	movabsq	$-0x61c8864680b583eb, %r11 # imm = 0x9E3779B97F4A7C15
               	imulq	%r11, %rax
               	movq	%rax, %rcx
               	shrq	$0x3c, %rcx
               	cmpl	$0x5, %ecx
               	jae	<addr>
               	leaq	<rip>, %r8 # <addr>
               	shrq	$0x20, %rax
               	movl	$0xba2e8ba3, %ecx       # imm = 0xBA2E8BA3
               	imulq	%rax, %rcx
               	shrq	$0x23, %rcx
               	imulq	$0xb, %rcx, %rcx
               	subq	%rcx, %rax
               	movl	(%r8,%rax,4), %eax
               	movl	%eax, %ecx
               	andl	$0x7f800000, %ecx       # imm = 0x7F800000
               	cmpl	$0x7f800000, %ecx       # imm = 0x7F800000
               	jne	<addr>
               	nopl	(%rax)
               	testl	$0x7fffff, %eax         # imm = 0x7FFFFF
               	je	<addr>
               	movl	$0x3f800000, %eax       # imm = 0x3F800000
               	movl	%eax, 0x18(%rsp)
               	vmovss	0x18(%rsp), %xmm3
               	vinsertps	$0x10, %xmm3, %xmm1, %xmm1 # xmm1 = xmm1[0],xmm3[0],xmm1[2,3]
               	movq	<rip>, %rax # <addr>
               	movq	%rax, %rcx
               	shrq	$0xc, %rcx
               	xorq	%rcx, %rax
               	movq	%rax, %rcx
               	shlq	$0x19, %rcx
               	xorq	%rcx, %rax
               	movq	%rax, %rcx
               	shrq	$0x1b, %rcx
               	xorq	%rcx, %rax
               	movq	%rax, <rip> # <addr>
               	movabsq	$-0x61c8864680b583eb, %r11 # imm = 0x9E3779B97F4A7C15
               	imulq	%r11, %rax
               	movq	%rax, %rcx
               	shrq	$0x3c, %rcx
               	cmpl	$0x5, %ecx
               	jae	<addr>
               	leaq	<rip>, %r8 # <addr>
               	shrq	$0x20, %rax
               	movl	$0xba2e8ba3, %ecx       # imm = 0xBA2E8BA3
               	imulq	%rax, %rcx
               	shrq	$0x23, %rcx
               	imulq	$0xb, %rcx, %rcx
               	subq	%rcx, %rax
               	movl	(%r8,%rax,4), %eax
               	movl	%eax, %ecx
               	andl	$0x7f800000, %ecx       # imm = 0x7F800000
               	cmpl	$0x7f800000, %ecx       # imm = 0x7F800000
               	jne	<addr>
               	nopl	(%rax)
               	testl	$0x7fffff, %eax         # imm = 0x7FFFFF
               	je	<addr>
               	movl	$0x3f800000, %eax       # imm = 0x3F800000
               	movl	%eax, 0x18(%rsp)
               	vmovss	0x18(%rsp), %xmm3
               	vinsertps	$0x10, %xmm3, %xmm2, %xmm2 # xmm2 = xmm2[0],xmm3[0],xmm2[2,3]
               	movq	<rip>, %rax # <addr>
               	movq	%rax, %rcx
               	shrq	$0xc, %rcx
               	xorq	%rcx, %rax
               	movq	%rax, %rcx
               	shlq	$0x19, %rcx
               	xorq	%rcx, %rax
               	movq	%rax, %rcx
               	shrq	$0x1b, %rcx
               	xorq	%rcx, %rax
               	movq	%rax, <rip> # <addr>
               	movabsq	$-0x61c8864680b583eb, %r11 # imm = 0x9E3779B97F4A7C15
               	imulq	%r11, %rax
               	movq	%rax, %rcx
               	shrq	$0x3c, %rcx
               	cmpl	$0x5, %ecx
               	jae	<addr>
               	leaq	<rip>, %r8 # <addr>
               	shrq	$0x20, %rax
               	movl	$0xba2e8ba3, %ecx       # imm = 0xBA2E8BA3
               	imulq	%rax, %rcx
               	shrq	$0x23, %rcx
               	imulq	$0xb, %rcx, %rcx
               	subq	%rcx, %rax
               	movl	(%r8,%rax,4), %eax
               	movl	%eax, %ecx
               	andl	$0x7f800000, %ecx       # imm = 0x7F800000
               	cmpl	$0x7f800000, %ecx       # imm = 0x7F800000
               	jne	<addr>
               	nopl	(%rax)
               	testl	$0x7fffff, %eax         # imm = 0x7FFFFF
               	je	<addr>
               	movl	$0x3f800000, %eax       # imm = 0x3F800000
               	movl	%eax, 0x18(%rsp)
               	vmovss	0x18(%rsp), %xmm3
               	vinsertps	$0x20, %xmm3, %xmm0, %xmm0 # xmm0 = xmm0[0,1],xmm3[0],xmm0[3]
               	movq	<rip>, %rax # <addr>
               	movq	%rax, %rcx
               	shrq	$0xc, %rcx
               	xorq	%rcx, %rax
               	movq	%rax, %rcx
               	shlq	$0x19, %rcx
               	xorq	%rcx, %rax
               	movq	%rax, %rcx
               	shrq	$0x1b, %rcx
               	xorq	%rcx, %rax
               	movq	%rax, <rip> # <addr>
               	movabsq	$-0x61c8864680b583eb, %r11 # imm = 0x9E3779B97F4A7C15
               	imulq	%r11, %rax
               	movq	%rax, %rcx
               	shrq	$0x3c, %rcx
               	cmpl	$0x5, %ecx
               	jae	<addr>
               	leaq	<rip>, %r8 # <addr>
               	shrq	$0x20, %rax
               	movl	$0xba2e8ba3, %ecx       # imm = 0xBA2E8BA3
               	imulq	%rax, %rcx
               	shrq	$0x23, %rcx
               	imulq	$0xb, %rcx, %rcx
               	subq	%rcx, %rax
               	movl	(%r8,%rax,4), %eax
               	movl	%eax, %ecx
               	andl	$0x7f800000, %ecx       # imm = 0x7F800000
               	cmpl	$0x7f800000, %ecx       # imm = 0x7F800000
               	jne	<addr>
               	nopl	(%rax)
               	testl	$0x7fffff, %eax         # imm = 0x7FFFFF
               	je	<addr>
               	movl	$0x3f800000, %eax       # imm = 0x3F800000
               	movl	%eax, 0x18(%rsp)
               	vmovss	0x18(%rsp), %xmm3
               	vinsertps	$0x20, %xmm3, %xmm1, %xmm1 # xmm1 = xmm1[0,1],xmm3[0],xmm1[3]
               	movq	<rip>, %rax # <addr>
               	movq	%rax, %rcx
               	shrq	$0xc, %rcx
               	xorq	%rcx, %rax
               	movq	%rax, %rcx
               	shlq	$0x19, %rcx
               	xorq	%rcx, %rax
               	movq	%rax, %rcx
               	shrq	$0x1b, %rcx
               	xorq	%rcx, %rax
               	movq	%rax, <rip> # <addr>
               	movabsq	$-0x61c8864680b583eb, %r11 # imm = 0x9E3779B97F4A7C15
               	imulq	%r11, %rax
               	movq	%rax, %rcx
               	shrq	$0x3c, %rcx
               	cmpl	$0x5, %ecx
               	jae	<addr>
               	leaq	<rip>, %r8 # <addr>
               	shrq	$0x20, %rax
               	movl	$0xba2e8ba3, %ecx       # imm = 0xBA2E8BA3
               	imulq	%rax, %rcx
               	shrq	$0x23, %rcx
               	imulq	$0xb, %rcx, %rcx
               	subq	%rcx, %rax
               	movl	(%r8,%rax,4), %eax
               	movl	%eax, %ecx
               	andl	$0x7f800000, %ecx       # imm = 0x7F800000
               	cmpl	$0x7f800000, %ecx       # imm = 0x7F800000
               	jne	<addr>
               	nopl	(%rax)
               	testl	$0x7fffff, %eax         # imm = 0x7FFFFF
               	je	<addr>
               	movl	$0x3f800000, %eax       # imm = 0x3F800000
               	movl	%eax, 0x18(%rsp)
               	vmovss	0x18(%rsp), %xmm3
               	vinsertps	$0x20, %xmm3, %xmm2, %xmm2 # xmm2 = xmm2[0,1],xmm3[0],xmm2[3]
               	movq	<rip>, %rax # <addr>
               	movq	%rax, %rcx
               	shrq	$0xc, %rcx
               	xorq	%rcx, %rax
               	movq	%rax, %rcx
               	shlq	$0x19, %rcx
               	xorq	%rcx, %rax
               	movq	%rax, %rcx
               	shrq	$0x1b, %rcx
               	xorq	%rcx, %rax
               	movq	%rax, <rip> # <addr>
               	movabsq	$-0x61c8864680b583eb, %r11 # imm = 0x9E3779B97F4A7C15
               	imulq	%r11, %rax
               	movq	%rax, %rcx
               	shrq	$0x3c, %rcx
               	cmpl	$0x5, %ecx
               	jae	<addr>
               	leaq	<rip>, %r8 # <addr>
               	shrq	$0x20, %rax
               	movl	$0xba2e8ba3, %ecx       # imm = 0xBA2E8BA3
               	imulq	%rax, %rcx
               	shrq	$0x23, %rcx
               	imulq	$0xb, %rcx, %rcx
               	subq	%rcx, %rax
               	movl	(%r8,%rax,4), %eax
               	movl	%eax, %ecx
               	andl	$0x7f800000, %ecx       # imm = 0x7F800000
               	cmpl	$0x7f800000, %ecx       # imm = 0x7F800000
               	jne	<addr>
               	nopl	(%rax)
               	testl	$0x7fffff, %eax         # imm = 0x7FFFFF
               	je	<addr>
               	movl	$0x3f800000, %eax       # imm = 0x3F800000
               	movl	%eax, 0x18(%rsp)
               	vmovss	0x18(%rsp), %xmm3
               	vinsertps	$0x30, %xmm3, %xmm0, %xmm0 # xmm0 = xmm0[0,1,2],xmm3[0]
               	movq	<rip>, %rax # <addr>
               	movq	%rax, %rcx
               	shrq	$0xc, %rcx
               	xorq	%rcx, %rax
               	movq	%rax, %rcx
               	shlq	$0x19, %rcx
               	xorq	%rcx, %rax
               	movq	%rax, %rcx
               	shrq	$0x1b, %rcx
               	xorq	%rcx, %rax
               	movq	%rax, <rip> # <addr>
               	movabsq	$-0x61c8864680b583eb, %r11 # imm = 0x9E3779B97F4A7C15
               	imulq	%r11, %rax
               	movq	%rax, %rcx
               	shrq	$0x3c, %rcx
               	cmpl	$0x5, %ecx
               	jae	<addr>
               	leaq	<rip>, %rdx # <addr>
               	shrq	$0x20, %rax
               	movl	$0xba2e8ba3, %ecx       # imm = 0xBA2E8BA3
               	imulq	%rax, %rcx
               	shrq	$0x23, %rcx
               	imulq	$0xb, %rcx, %rcx
               	subq	%rcx, %rax
               	movl	(%rdx,%rax,4), %eax
               	movl	%eax, %ecx
               	andl	$0x7f800000, %ecx       # imm = 0x7F800000
               	cmpl	$0x7f800000, %ecx       # imm = 0x7F800000
               	jne	<addr>
               	nopl	(%rax,%rax)
               	testl	$0x7fffff, %eax         # imm = 0x7FFFFF
               	je	<addr>
               	movl	$0x3f800000, %eax       # imm = 0x3F800000
               	movl	%eax, 0x18(%rsp)
               	vmovss	0x18(%rsp), %xmm3
               	vinsertps	$0x30, %xmm3, %xmm1, %xmm1 # xmm1 = xmm1[0,1,2],xmm3[0]
               	movq	<rip>, %rax # <addr>
               	movq	%rax, %rcx
               	shrq	$0xc, %rcx
               	xorq	%rcx, %rax
               	movq	%rax, %rcx
               	shlq	$0x19, %rcx
               	xorq	%rcx, %rax
               	movq	%rax, %rcx
               	shrq	$0x1b, %rcx
               	xorq	%rcx, %rax
               	movq	%rax, <rip> # <addr>
               	movabsq	$-0x61c8864680b583eb, %r11 # imm = 0x9E3779B97F4A7C15
               	imulq	%r11, %rax
               	movq	%rax, %rcx
               	shrq	$0x3c, %rcx
               	cmpl	$0x5, %ecx
               	jae	<addr>
               	leaq	<rip>, %rdx # <addr>
               	shrq	$0x20, %rax
               	movl	$0xba2e8ba3, %ecx       # imm = 0xBA2E8BA3
               	imulq	%rax, %rcx
               	shrq	$0x23, %rcx
               	imulq	$0xb, %rcx, %rcx
               	subq	%rcx, %rax
               	movl	(%rdx,%rax,4), %eax
               	movl	%eax, %ecx
               	andl	$0x7f800000, %ecx       # imm = 0x7F800000
               	cmpl	$0x7f800000, %ecx       # imm = 0x7F800000
               	jne	<addr>
               	nopl	(%rax,%rax)
               	testl	$0x7fffff, %eax         # imm = 0x7FFFFF
               	je	<addr>
               	movl	$0x3f800000, %eax       # imm = 0x3F800000
               	movl	%eax, 0x18(%rsp)
               	vmovss	0x18(%rsp), %xmm3
               	vinsertps	$0x30, %xmm3, %xmm2, %xmm2 # xmm2 = xmm2[0,1,2],xmm3[0]
               	movq	<rip>, %rax # <addr>
               	movq	%rax, %rcx
               	shrq	$0xc, %rcx
               	xorq	%rcx, %rax
               	movq	%rax, %rcx
               	shlq	$0x19, %rcx
               	xorq	%rcx, %rax
               	movq	%rax, %rcx
               	shrq	$0x1b, %rcx
               	xorq	%rcx, %rax
               	movq	%rax, <rip> # <addr>
               	movabsq	$-0x61c8864680b583eb, %r11 # imm = 0x9E3779B97F4A7C15
               	imulq	%r11, %rax
               	movq	%rax, %rcx
               	shrq	$0x3c, %rcx
               	cmpl	$0x5, %ecx
               	jae	<addr>
               	leaq	<rip>, %rdx # <addr>
               	shrq	$0x20, %rax
               	movl	$0xba2e8ba3, %ecx       # imm = 0xBA2E8BA3
               	imulq	%rax, %rcx
               	shrq	$0x23, %rcx
               	imulq	$0xb, %rcx, %rcx
               	subq	%rcx, %rax
               	movl	(%rdx,%rax,4), %eax
               	movl	%eax, %ecx
               	andl	$0x7f800000, %ecx       # imm = 0x7F800000
               	cmpl	$0x7f800000, %ecx       # imm = 0x7F800000
               	jne	<addr>
               	nopl	(%rax,%rax)
               	testl	$0x7fffff, %eax         # imm = 0x7FFFFF
               	je	<addr>
               	movl	$0x3f800000, %eax       # imm = 0x3F800000
               	movl	%eax, %cs:0x18(%rsp)
               	vmovss	0x18(%rsp), %xmm3
               	movq	<rip>, %rax # <addr>
               	movq	%rax, %rcx
               	shrq	$0xc, %rcx
               	xorq	%rcx, %rax
               	movq	%rax, %rcx
               	shlq	$0x19, %rcx
               	xorq	%rcx, %rax
               	movq	%rax, %rcx
               	shrq	$0x1b, %rcx
               	xorq	%rcx, %rax
               	movq	%rax, <rip> # <addr>
               	movabsq	$-0x61c8864680b583eb, %r11 # imm = 0x9E3779B97F4A7C15
               	imulq	%r11, %rax
               	movq	%rax, %rcx
               	shrq	$0x3c, %rcx
               	cmpl	$0x5, %ecx
               	jae	<addr>
               	leaq	<rip>, %rdx # <addr>
               	shrq	$0x20, %rax
               	movl	$0xba2e8ba3, %ecx       # imm = 0xBA2E8BA3
               	imulq	%rax, %rcx
               	shrq	$0x23, %rcx
               	imulq	$0xb, %rcx, %rcx
               	subq	%rcx, %rax
               	movl	(%rdx,%rax,4), %eax
               	movl	%eax, %ecx
               	andl	$0x7f800000, %ecx       # imm = 0x7F800000
               	cmpl	$0x7f800000, %ecx       # imm = 0x7F800000
               	jne	<addr>
               	nopl	(%rax,%rax)
               	testl	$0x7fffff, %eax         # imm = 0x7FFFFF
               	je	<addr>
               	movl	$0x3f800000, %eax       # imm = 0x3F800000
               	movl	%eax, %cs:0x18(%rsp)
               	vmovss	0x18(%rsp), %xmm4
               	movq	<rip>, %rax # <addr>
               	movq	%rax, %rcx
               	shrq	$0xc, %rcx
               	xorq	%rcx, %rax
               	movq	%rax, %rcx
               	shlq	$0x19, %rcx
               	xorq	%rcx, %rax
               	movq	%rax, %rcx
               	shrq	$0x1b, %rcx
               	xorq	%rcx, %rax
               	movq	%rax, <rip> # <addr>
               	movabsq	$-0x61c8864680b583eb, %r11 # imm = 0x9E3779B97F4A7C15
               	imulq	%r11, %rax
               	movq	%rax, %rcx
               	shrq	$0x3c, %rcx
               	cmpl	$0x5, %ecx
               	jae	<addr>
               	leaq	<rip>, %rdx # <addr>
               	shrq	$0x20, %rax
               	movl	$0xba2e8ba3, %ecx       # imm = 0xBA2E8BA3
               	imulq	%rax, %rcx
               	shrq	$0x23, %rcx
               	imulq	$0xb, %rcx, %rcx
               	subq	%rcx, %rax
               	movl	(%rdx,%rax,4), %eax
               	movl	%eax, %ecx
               	andl	$0x7f800000, %ecx       # imm = 0x7F800000
               	cmpl	$0x7f800000, %ecx       # imm = 0x7F800000
               	jne	<addr>
               	nopl	(%rax,%rax)
               	testl	$0x7fffff, %eax         # imm = 0x7FFFFF
               	je	<addr>
               	movl	$0x3f800000, %eax       # imm = 0x3F800000
               	movl	%eax, %cs:0x18(%rsp)
               	vmovss	0x18(%rsp), %xmm5
               	movq	<rip>, %rax # <addr>
               	movq	%rax, %rcx
               	shrq	$0xc, %rcx
               	xorq	%rcx, %rax
               	movq	%rax, %rcx
               	shlq	$0x19, %rcx
               	xorq	%rcx, %rax
               	movq	%rax, %rcx
               	shrq	$0x1b, %rcx
               	xorq	%rcx, %rax
               	movq	%rax, <rip> # <addr>
               	movabsq	$-0x61c8864680b583eb, %r11 # imm = 0x9E3779B97F4A7C15
               	imulq	%r11, %rax
               	movq	%rax, %rcx
               	shrq	$0x3c, %rcx
               	cmpl	$0x5, %ecx
               	jae	<addr>
               	leaq	<rip>, %rdx # <addr>
               	shrq	$0x20, %rax
               	movl	$0xba2e8ba3, %ecx       # imm = 0xBA2E8BA3
               	imulq	%rax, %rcx
               	shrq	$0x23, %rcx
               	imulq	$0xb, %rcx, %rcx
               	subq	%rcx, %rax
               	movl	(%rdx,%rax,4), %eax
               	movl	%eax, %ecx
               	andl	$0x7f800000, %ecx       # imm = 0x7F800000
               	cmpl	$0x7f800000, %ecx       # imm = 0x7F800000
               	jne	<addr>
               	nopl	(%rax,%rax)
               	testl	$0x7fffff, %eax         # imm = 0x7FFFFF
               	je	<addr>
               	movl	$0x3f800000, %eax       # imm = 0x3F800000
               	movl	%eax, 0x18(%rsp)
               	vmovss	0x18(%rsp), %xmm6
               	vinsertps	$0x10, %xmm6, %xmm3, %xmm3 # xmm3 = xmm3[0],xmm6[0],xmm3[2,3]
               	movq	<rip>, %rax # <addr>
               	movq	%rax, %rcx
               	shrq	$0xc, %rcx
               	xorq	%rcx, %rax
               	movq	%rax, %rcx
               	shlq	$0x19, %rcx
               	xorq	%rcx, %rax
               	movq	%rax, %rcx
               	shrq	$0x1b, %rcx
               	xorq	%rcx, %rax
               	movq	%rax, <rip> # <addr>
               	movabsq	$-0x61c8864680b583eb, %r11 # imm = 0x9E3779B97F4A7C15
               	imulq	%r11, %rax
               	movq	%rax, %rcx
               	shrq	$0x3c, %rcx
               	cmpl	$0x5, %ecx
               	jae	<addr>
               	leaq	<rip>, %rdx # <addr>
               	shrq	$0x20, %rax
               	movl	$0xba2e8ba3, %ecx       # imm = 0xBA2E8BA3
               	imulq	%rax, %rcx
               	shrq	$0x23, %rcx
               	imulq	$0xb, %rcx, %rcx
               	subq	%rcx, %rax
               	movl	(%rdx,%rax,4), %eax
               	movl	%eax, %ecx
               	andl	$0x7f800000, %ecx       # imm = 0x7F800000
               	cmpl	$0x7f800000, %ecx       # imm = 0x7F800000
               	jne	<addr>
               	nopl	(%rax,%rax)
               	testl	$0x7fffff, %eax         # imm = 0x7FFFFF
               	je	<addr>
               	movl	$0x3f800000, %eax       # imm = 0x3F800000
               	movl	%eax, 0x18(%rsp)
               	vmovss	0x18(%rsp), %xmm6
               	vinsertps	$0x10, %xmm6, %xmm4, %xmm4 # xmm4 = xmm4[0],xmm6[0],xmm4[2,3]
               	movq	<rip>, %rax # <addr>
               	movq	%rax, %rcx
               	shrq	$0xc, %rcx
               	xorq	%rcx, %rax
               	movq	%rax, %rcx
               	shlq	$0x19, %rcx
               	xorq	%rcx, %rax
               	movq	%rax, %rcx
               	shrq	$0x1b, %rcx
               	xorq	%rcx, %rax
               	movq	%rax, <rip> # <addr>
               	movabsq	$-0x61c8864680b583eb, %r11 # imm = 0x9E3779B97F4A7C15
               	imulq	%r11, %rax
               	movq	%rax, %rcx
               	shrq	$0x3c, %rcx
               	cmpl	$0x5, %ecx
               	jae	<addr>
               	leaq	<rip>, %rdx # <addr>
               	shrq	$0x20, %rax
               	movl	$0xba2e8ba3, %ecx       # imm = 0xBA2E8BA3
               	imulq	%rax, %rcx
               	shrq	$0x23, %rcx
               	imulq	$0xb, %rcx, %rcx
               	subq	%rcx, %rax
               	movl	(%rdx,%rax,4), %eax
               	movl	%eax, %ecx
               	andl	$0x7f800000, %ecx       # imm = 0x7F800000
               	cmpl	$0x7f800000, %ecx       # imm = 0x7F800000
               	jne	<addr>
               	nopl	(%rax,%rax)
               	testl	$0x7fffff, %eax         # imm = 0x7FFFFF
               	je	<addr>
               	movl	$0x3f800000, %eax       # imm = 0x3F800000
               	movl	%eax, 0x18(%rsp)
               	vmovss	0x18(%rsp), %xmm6
               	vinsertps	$0x10, %xmm6, %xmm5, %xmm5 # xmm5 = xmm5[0],xmm6[0],xmm5[2,3]
               	movq	<rip>, %rax # <addr>
               	movq	%rax, %rcx
               	shrq	$0xc, %rcx
               	xorq	%rcx, %rax
               	movq	%rax, %rcx
               	shlq	$0x19, %rcx
               	xorq	%rcx, %rax
               	movq	%rax, %rcx
               	shrq	$0x1b, %rcx
               	xorq	%rcx, %rax
               	movq	%rax, <rip> # <addr>
               	movabsq	$-0x61c8864680b583eb, %r11 # imm = 0x9E3779B97F4A7C15
               	imulq	%r11, %rax
               	movq	%rax, %rcx
               	shrq	$0x3c, %rcx
               	cmpl	$0x5, %ecx
               	jae	<addr>
               	leaq	<rip>, %rdx # <addr>
               	shrq	$0x20, %rax
               	movl	$0xba2e8ba3, %ecx       # imm = 0xBA2E8BA3
               	imulq	%rax, %rcx
               	shrq	$0x23, %rcx
               	imulq	$0xb, %rcx, %rcx
               	subq	%rcx, %rax
               	movl	(%rdx,%rax,4), %eax
               	movl	%eax, %ecx
               	andl	$0x7f800000, %ecx       # imm = 0x7F800000
               	cmpl	$0x7f800000, %ecx       # imm = 0x7F800000
               	jne	<addr>
               	nopl	(%rax,%rax)
               	testl	$0x7fffff, %eax         # imm = 0x7FFFFF
               	je	<addr>
               	movl	$0x3f800000, %eax       # imm = 0x3F800000
               	movl	%eax, 0x18(%rsp)
               	vmovss	0x18(%rsp), %xmm6
               	vinsertps	$0x20, %xmm6, %xmm3, %xmm3 # xmm3 = xmm3[0,1],xmm6[0],xmm3[3]
               	movq	<rip>, %rax # <addr>
               	movq	%rax, %rcx
               	shrq	$0xc, %rcx
               	xorq	%rcx, %rax
               	movq	%rax, %rcx
               	shlq	$0x19, %rcx
               	xorq	%rcx, %rax
               	movq	%rax, %rcx
               	shrq	$0x1b, %rcx
               	xorq	%rcx, %rax
               	movq	%rax, <rip> # <addr>
               	movabsq	$-0x61c8864680b583eb, %r11 # imm = 0x9E3779B97F4A7C15
               	imulq	%r11, %rax
               	movq	%rax, %rcx
               	shrq	$0x3c, %rcx
               	cmpl	$0x5, %ecx
               	jae	<addr>
               	leaq	<rip>, %rdx # <addr>
               	shrq	$0x20, %rax
               	movl	$0xba2e8ba3, %ecx       # imm = 0xBA2E8BA3
               	imulq	%rax, %rcx
               	shrq	$0x23, %rcx
               	imulq	$0xb, %rcx, %rcx
               	subq	%rcx, %rax
               	movl	(%rdx,%rax,4), %eax
               	movl	%eax, %ecx
               	andl	$0x7f800000, %ecx       # imm = 0x7F800000
               	cmpl	$0x7f800000, %ecx       # imm = 0x7F800000
               	jne	<addr>
               	nopl	(%rax,%rax)
               	testl	$0x7fffff, %eax         # imm = 0x7FFFFF
               	je	<addr>
               	movl	$0x3f800000, %eax       # imm = 0x3F800000
               	movl	%eax, 0x18(%rsp)
               	vmovss	0x18(%rsp), %xmm6
               	vinsertps	$0x20, %xmm6, %xmm4, %xmm4 # xmm4 = xmm4[0,1],xmm6[0],xmm4[3]
               	movq	<rip>, %rax # <addr>
               	movq	%rax, %rcx
               	shrq	$0xc, %rcx
               	xorq	%rcx, %rax
               	movq	%rax, %rcx
               	shlq	$0x19, %rcx
               	xorq	%rcx, %rax
               	movq	%rax, %rcx
               	shrq	$0x1b, %rcx
               	xorq	%rcx, %rax
               	movq	%rax, <rip> # <addr>
               	movabsq	$-0x61c8864680b583eb, %r11 # imm = 0x9E3779B97F4A7C15
               	imulq	%r11, %rax
               	movq	%rax, %rcx
               	shrq	$0x3c, %rcx
               	cmpl	$0x5, %ecx
               	jae	<addr>
               	leaq	<rip>, %rdx # <addr>
               	shrq	$0x20, %rax
               	movl	$0xba2e8ba3, %ecx       # imm = 0xBA2E8BA3
               	imulq	%rax, %rcx
               	shrq	$0x23, %rcx
               	imulq	$0xb, %rcx, %rcx
               	subq	%rcx, %rax
               	movl	(%rdx,%rax,4), %eax
               	movl	%eax, %ecx
               	andl	$0x7f800000, %ecx       # imm = 0x7F800000
               	cmpl	$0x7f800000, %ecx       # imm = 0x7F800000
               	jne	<addr>
               	nopl	(%rax,%rax)
               	testl	$0x7fffff, %eax         # imm = 0x7FFFFF
               	je	<addr>
               	movl	$0x3f800000, %eax       # imm = 0x3F800000
               	movl	%eax, 0x18(%rsp)
               	vmovss	0x18(%rsp), %xmm6
               	vinsertps	$0x20, %xmm6, %xmm5, %xmm5 # xmm5 = xmm5[0,1],xmm6[0],xmm5[3]
               	movq	<rip>, %rax # <addr>
               	movq	%rax, %rcx
               	shrq	$0xc, %rcx
               	xorq	%rcx, %rax
               	movq	%rax, %rcx
               	shlq	$0x19, %rcx
               	xorq	%rcx, %rax
               	movq	%rax, %rcx
               	shrq	$0x1b, %rcx
               	xorq	%rcx, %rax
               	movq	%rax, <rip> # <addr>
               	movabsq	$-0x61c8864680b583eb, %r11 # imm = 0x9E3779B97F4A7C15
               	imulq	%r11, %rax
               	movq	%rax, %rcx
               	shrq	$0x3c, %rcx
               	cmpl	$0x5, %ecx
               	jae	<addr>
               	leaq	<rip>, %rdx # <addr>
               	shrq	$0x20, %rax
               	movl	$0xba2e8ba3, %ecx       # imm = 0xBA2E8BA3
               	imulq	%rax, %rcx
               	shrq	$0x23, %rcx
               	imulq	$0xb, %rcx, %rcx
               	subq	%rcx, %rax
               	movl	(%rdx,%rax,4), %eax
               	movl	%eax, %ecx
               	andl	$0x7f800000, %ecx       # imm = 0x7F800000
               	cmpl	$0x7f800000, %ecx       # imm = 0x7F800000
               	jne	<addr>
               	nopl	(%rax,%rax)
               	testl	$0x7fffff, %eax         # imm = 0x7FFFFF
               	je	<addr>
               	movl	$0x3f800000, %eax       # imm = 0x3F800000
               	movl	%eax, 0x18(%rsp)
               	vmovss	0x18(%rsp), %xmm6
               	vinsertps	$0x30, %xmm6, %xmm3, %xmm3 # xmm3 = xmm3[0,1,2],xmm6[0]
               	vinserti128	$0x1, %xmm3, %ymm0, %ymm0
               	movq	<rip>, %rax # <addr>
               	movq	%rax, %rcx
               	shrq	$0xc, %rcx
               	xorq	%rcx, %rax
               	movq	%rax, %rcx
               	shlq	$0x19, %rcx
               	xorq	%rcx, %rax
               	movq	%rax, %rcx
               	shrq	$0x1b, %rcx
               	xorq	%rcx, %rax
               	movq	%rax, <rip> # <addr>
               	movabsq	$-0x61c8864680b583eb, %r11 # imm = 0x9E3779B97F4A7C15
               	imulq	%r11, %rax
               	movq	%rax, %rcx
               	shrq	$0x3c, %rcx
               	cmpl	$0x5, %ecx
               	jae	<addr>
               	leaq	<rip>, %rdx # <addr>
               	shrq	$0x20, %rax
               	movl	$0xba2e8ba3, %ecx       # imm = 0xBA2E8BA3
               	imulq	%rax, %rcx
               	shrq	$0x23, %rcx
               	imulq	$0xb, %rcx, %rcx
               	subq	%rcx, %rax
               	movl	(%rdx,%rax,4), %eax
               	movl	%eax, %ecx
               	andl	$0x7f800000, %ecx       # imm = 0x7F800000
               	cmpl	$0x7f800000, %ecx       # imm = 0x7F800000
               	jne	<addr>
               	nop
               	testl	$0x7fffff, %eax         # imm = 0x7FFFFF
               	je	<addr>
               	movl	$0x3f800000, %eax       # imm = 0x3F800000
               	movl	%eax, 0x18(%rsp)
               	vmovss	0x18(%rsp), %xmm3
               	vinsertps	$0x30, %xmm3, %xmm4, %xmm3 # xmm3 = xmm4[0,1,2],xmm3[0]
               	vinserti128	$0x1, %xmm3, %ymm1, %ymm1
               	movq	<rip>, %rax # <addr>
               	movq	%rax, %rcx
               	shrq	$0xc, %rcx
               	xorq	%rcx, %rax
               	movq	%rax, %rcx
               	shlq	$0x19, %rcx
               	xorq	%rcx, %rax
               	movq	%rax, %rcx
               	shrq	$0x1b, %rcx
               	xorq	%rcx, %rax
               	movq	%rax, <rip> # <addr>
               	movabsq	$-0x61c8864680b583eb, %r11 # imm = 0x9E3779B97F4A7C15
               	imulq	%r11, %rax
               	movq	%rax, %rcx
               	shrq	$0x3c, %rcx
               	cmpl	$0x5, %ecx
               	jae	<addr>
               	leaq	<rip>, %rdx # <addr>
               	shrq	$0x20, %rax
               	movl	$0xba2e8ba3, %ecx       # imm = 0xBA2E8BA3
               	imulq	%rax, %rcx
               	shrq	$0x23, %rcx
               	imulq	$0xb, %rcx, %rcx
               	subq	%rcx, %rax
               	movl	(%rdx,%rax,4), %eax
               	movl	%eax, %ecx
               	andl	$0x7f800000, %ecx       # imm = 0x7F800000
               	cmpl	$0x7f800000, %ecx       # imm = 0x7F800000
               	jne	<addr>
               	nop
               	testl	$0x7fffff, %eax         # imm = 0x7FFFFF
               	je	<addr>
               	movl	$0x3f800000, %eax       # imm = 0x3F800000
               	movl	%eax, 0x18(%rsp)
               	vmovss	0x18(%rsp), %xmm3
               	vmovaps	%xmm5, %xmm4
               	vinsertps	$0x30, %xmm3, %xmm4, %xmm3 # xmm3 = xmm4[0,1,2],xmm3[0]
               	vinserti128	$0x1, %xmm3, %ymm2, %ymm2
               	movq	<rip>, %rax # <addr>
               	movq	%rax, %rcx
               	shrq	$0xc, %rcx
               	xorq	%rcx, %rax
               	movq	%rax, %rcx
               	shlq	$0x19, %rcx
               	xorq	%rcx, %rax
               	movq	%rax, %rcx
               	shrq	$0x1b, %rcx
               	xorq	%rcx, %rax
               	movq	%rax, <rip> # <addr>
               	movabsq	$-0x61c8864680b583eb, %rcx # imm = 0x9E3779B97F4A7C15
               	imulq	%rax, %rcx
               	movq	%rcx, %rdx
               	shrq	$0x3c, %rdx
               	cmpl	$0x5, %edx
               	jae	<addr>
               	leaq	<rip>, %rdx # <addr>
               	shrq	$0x20, %rcx
               	movq	%rcx, %rax
               	shrq	%rax
               	imulq	$0x66666667, %rax, %rax # imm = 0x66666667
               	shrq	$0x21, %rax
               	imulq	$0xa, %rax, %rax
               	subq	%rax, %rcx
               	movq	(%rdx,%rcx,8), %rax
               	movabsq	$0x7ff0000000000000, %rcx # imm = 0x7FF0000000000000
               	andq	%rax, %rcx
               	movabsq	$0x7ff0000000000000, %r11 # imm = 0x7FF0000000000000
               	cmpq	%r11, %rcx
               	jne	<addr>
               	movabsq	$0xfffffffffffff, %rcx  # imm = 0xFFFFFFFFFFFFF
               	andq	%rax, %rcx
               	testq	%rcx, %rcx
               	je	<addr>
               	movabsq	$0x3ff0000000000000, %rax # imm = 0x3FF0000000000000
               	vmovq	%rax, %xmm3
               	movq	<rip>, %rax # <addr>
               	movq	%rax, %rcx
               	shrq	$0xc, %rcx
               	xorq	%rcx, %rax
               	movq	%rax, %rcx
               	shlq	$0x19, %rcx
               	xorq	%rcx, %rax
               	movq	%rax, %rcx
               	shrq	$0x1b, %rcx
               	xorq	%rcx, %rax
               	movq	%rax, <rip> # <addr>
               	movabsq	$-0x61c8864680b583eb, %rcx # imm = 0x9E3779B97F4A7C15
               	imulq	%rax, %rcx
               	movq	%rcx, %rsi
               	shrq	$0x3c, %rsi
               	cmpl	$0x5, %esi
               	jae	<addr>
               	leaq	<rip>, %rsi # <addr>
               	shrq	$0x20, %rcx
               	movq	%rcx, %rax
               	shrq	%rax
               	imulq	$0x66666667, %rax, %rax # imm = 0x66666667
               	shrq	$0x21, %rax
               	imulq	$0xa, %rax, %rax
               	subq	%rax, %rcx
               	movq	(%rsi,%rcx,8), %rax
               	movabsq	$0x7ff0000000000000, %rcx # imm = 0x7FF0000000000000
               	andq	%rax, %rcx
               	movabsq	$0x7ff0000000000000, %r11 # imm = 0x7FF0000000000000
               	cmpq	%r11, %rcx
               	jne	<addr>
               	movabsq	$0xfffffffffffff, %rcx  # imm = 0xFFFFFFFFFFFFF
               	andq	%rax, %rcx
               	testq	%rcx, %rcx
               	je	<addr>
               	movabsq	$0x3ff0000000000000, %rax # imm = 0x3FF0000000000000
               	vmovq	%rax, %xmm4
               	movq	<rip>, %rax # <addr>
               	movq	%rax, %rcx
               	shrq	$0xc, %rcx
               	xorq	%rcx, %rax
               	movq	%rax, %rcx
               	shlq	$0x19, %rcx
               	xorq	%rcx, %rax
               	movq	%rax, %rcx
               	shrq	$0x1b, %rcx
               	xorq	%rcx, %rax
               	movq	%rax, <rip> # <addr>
               	movabsq	$-0x61c8864680b583eb, %rcx # imm = 0x9E3779B97F4A7C15
               	imulq	%rax, %rcx
               	movq	%rcx, %rdi
               	shrq	$0x3c, %rdi
               	cmpl	$0x5, %edi
               	jae	<addr>
               	leaq	<rip>, %rdi # <addr>
               	shrq	$0x20, %rcx
               	movq	%rcx, %rax
               	shrq	%rax
               	imulq	$0x66666667, %rax, %rax # imm = 0x66666667
               	shrq	$0x21, %rax
               	imulq	$0xa, %rax, %rax
               	subq	%rax, %rcx
               	movq	(%rdi,%rcx,8), %rax
               	movabsq	$0x7ff0000000000000, %rcx # imm = 0x7FF0000000000000
               	andq	%rax, %rcx
               	movabsq	$0x7ff0000000000000, %r11 # imm = 0x7FF0000000000000
               	cmpq	%r11, %rcx
               	jne	<addr>
               	movabsq	$0xfffffffffffff, %rcx  # imm = 0xFFFFFFFFFFFFF
               	andq	%rax, %rcx
               	testq	%rcx, %rcx
               	je	<addr>
               	movabsq	$0x3ff0000000000000, %rax # imm = 0x3FF0000000000000
               	vmovq	%rax, %xmm5
               	movq	<rip>, %rax # <addr>
               	movq	%rax, %rcx
               	shrq	$0xc, %rcx
               	xorq	%rcx, %rax
               	movq	%rax, %rcx
               	shlq	$0x19, %rcx
               	xorq	%rcx, %rax
               	movq	%rax, %rcx
               	shrq	$0x1b, %rcx
               	xorq	%rcx, %rax
               	movq	%rax, <rip> # <addr>
               	movabsq	$-0x61c8864680b583eb, %rcx # imm = 0x9E3779B97F4A7C15
               	imulq	%rax, %rcx
               	movq	%rcx, %r8
               	shrq	$0x3c, %r8
               	cmpl	$0x5, %r8d
               	jae	<addr>
               	leaq	<rip>, %r8 # <addr>
               	shrq	$0x20, %rcx
               	movq	%rcx, %rax
               	shrq	%rax
               	imulq	$0x66666667, %rax, %rax # imm = 0x66666667
               	shrq	$0x21, %rax
               	imulq	$0xa, %rax, %rax
               	subq	%rax, %rcx
               	movq	(%r8,%rcx,8), %rax
               	movabsq	$0x7ff0000000000000, %rcx # imm = 0x7FF0000000000000
               	andq	%rax, %rcx
               	movabsq	$0x7ff0000000000000, %r11 # imm = 0x7FF0000000000000
               	cmpq	%r11, %rcx
               	jne	<addr>
               	movabsq	$0xfffffffffffff, %rcx  # imm = 0xFFFFFFFFFFFFF
               	andq	%rax, %rcx
               	testq	%rcx, %rcx
               	je	<addr>
               	movabsq	$0x3ff0000000000000, %rax # imm = 0x3FF0000000000000
               	vmovq	%rax, %xmm6
               	vunpcklpd	%xmm6, %xmm3, %xmm3 # xmm3 = xmm3[0],xmm6[0]
               	movq	<rip>, %rax # <addr>
               	movq	%rax, %rcx
               	shrq	$0xc, %rcx
               	xorq	%rcx, %rax
               	movq	%rax, %rcx
               	shlq	$0x19, %rcx
               	xorq	%rcx, %rax
               	movq	%rax, %rcx
               	shrq	$0x1b, %rcx
               	xorq	%rcx, %rax
               	movq	%rax, <rip> # <addr>
               	movabsq	$-0x61c8864680b583eb, %rcx # imm = 0x9E3779B97F4A7C15
               	imulq	%rax, %rcx
               	movq	%rcx, %rdx
               	shrq	$0x3c, %rdx
               	cmpl	$0x5, %edx
               	jae	<addr>
               	leaq	<rip>, %rdx # <addr>
               	shrq	$0x20, %rcx
               	movq	%rcx, %rax
               	shrq	%rax
               	imulq	$0x66666667, %rax, %rax # imm = 0x66666667
               	shrq	$0x21, %rax
               	imulq	$0xa, %rax, %rax
               	subq	%rax, %rcx
               	movq	(%rdx,%rcx,8), %rax
               	movabsq	$0x7ff0000000000000, %rcx # imm = 0x7FF0000000000000
               	andq	%rax, %rcx
               	movabsq	$0x7ff0000000000000, %r11 # imm = 0x7FF0000000000000
               	cmpq	%r11, %rcx
               	jne	<addr>
               	movabsq	$0xfffffffffffff, %rcx  # imm = 0xFFFFFFFFFFFFF
               	andq	%rax, %rcx
               	testq	%rcx, %rcx
               	je	<addr>
               	movabsq	$0x3ff0000000000000, %rax # imm = 0x3FF0000000000000
               	vmovq	%rax, %xmm6
               	vunpcklpd	%xmm6, %xmm4, %xmm4 # xmm4 = xmm4[0],xmm6[0]
               	movq	<rip>, %rax # <addr>
               	movq	%rax, %rcx
               	shrq	$0xc, %rcx
               	xorq	%rcx, %rax
               	movq	%rax, %rcx
               	shlq	$0x19, %rcx
               	xorq	%rcx, %rax
               	movq	%rax, %rcx
               	shrq	$0x1b, %rcx
               	xorq	%rcx, %rax
               	movq	%rax, <rip> # <addr>
               	movabsq	$-0x61c8864680b583eb, %rcx # imm = 0x9E3779B97F4A7C15
               	imulq	%rax, %rcx
               	movq	%rcx, %rdx
               	shrq	$0x3c, %rdx
               	cmpl	$0x5, %edx
               	jae	<addr>
               	leaq	<rip>, %rdx # <addr>
               	shrq	$0x20, %rcx
               	movq	%rcx, %rax
               	shrq	%rax
               	imulq	$0x66666667, %rax, %rax # imm = 0x66666667
               	shrq	$0x21, %rax
               	imulq	$0xa, %rax, %rax
               	subq	%rax, %rcx
               	movq	(%rdx,%rcx,8), %rax
               	movabsq	$0x7ff0000000000000, %rcx # imm = 0x7FF0000000000000
               	andq	%rax, %rcx
               	movabsq	$0x7ff0000000000000, %r11 # imm = 0x7FF0000000000000
               	cmpq	%r11, %rcx
               	jne	<addr>
               	movabsq	$0xfffffffffffff, %rcx  # imm = 0xFFFFFFFFFFFFF
               	andq	%rax, %rcx
               	testq	%rcx, %rcx
               	je	<addr>
               	movabsq	$0x3ff0000000000000, %rax # imm = 0x3FF0000000000000
               	vmovq	%rax, %xmm6
               	vunpcklpd	%xmm6, %xmm5, %xmm5 # xmm5 = xmm5[0],xmm6[0]
               	movq	<rip>, %rax # <addr>
               	movq	%rax, %rcx
               	shrq	$0xc, %rcx
               	xorq	%rcx, %rax
               	movq	%rax, %rcx
               	shlq	$0x19, %rcx
               	xorq	%rcx, %rax
               	movq	%rax, %rcx
               	shrq	$0x1b, %rcx
               	xorq	%rcx, %rax
               	movq	%rax, <rip> # <addr>
               	movabsq	$-0x61c8864680b583eb, %rcx # imm = 0x9E3779B97F4A7C15
               	imulq	%rax, %rcx
               	movq	%rcx, %rdx
               	shrq	$0x3c, %rdx
               	cmpl	$0x5, %edx
               	jae	<addr>
               	leaq	<rip>, %rdx # <addr>
               	shrq	$0x20, %rcx
               	movq	%rcx, %rax
               	shrq	%rax
               	imulq	$0x66666667, %rax, %rax # imm = 0x66666667
               	shrq	$0x21, %rax
               	imulq	$0xa, %rax, %rax
               	subq	%rax, %rcx
               	movq	(%rdx,%rcx,8), %rax
               	movabsq	$0x7ff0000000000000, %rcx # imm = 0x7FF0000000000000
               	andq	%rax, %rcx
               	movabsq	$0x7ff0000000000000, %r11 # imm = 0x7FF0000000000000
               	cmpq	%r11, %rcx
               	jne	<addr>
               	movabsq	$0xfffffffffffff, %rcx  # imm = 0xFFFFFFFFFFFFF
               	andq	%rax, %rcx
               	testq	%rcx, %rcx
               	je	<addr>
               	movabsq	$0x3ff0000000000000, %rax # imm = 0x3FF0000000000000
               	vmovq	%rax, %xmm6
               	movq	<rip>, %rax # <addr>
               	movq	%rax, %rcx
               	shrq	$0xc, %rcx
               	xorq	%rcx, %rax
               	movq	%rax, %rcx
               	shlq	$0x19, %rcx
               	xorq	%rcx, %rax
               	movq	%rax, %rcx
               	shrq	$0x1b, %rcx
               	xorq	%rcx, %rax
               	movq	%rax, <rip> # <addr>
               	movabsq	$-0x61c8864680b583eb, %rcx # imm = 0x9E3779B97F4A7C15
               	imulq	%rax, %rcx
               	movq	%rcx, %rdx
               	shrq	$0x3c, %rdx
               	cmpl	$0x5, %edx
               	jae	<addr>
               	leaq	<rip>, %rdx # <addr>
               	shrq	$0x20, %rcx
               	movq	%rcx, %rax
               	shrq	%rax
               	imulq	$0x66666667, %rax, %rax # imm = 0x66666667
               	shrq	$0x21, %rax
               	imulq	$0xa, %rax, %rax
               	subq	%rax, %rcx
               	movq	(%rdx,%rcx,8), %rax
               	movabsq	$0x7ff0000000000000, %rcx # imm = 0x7FF0000000000000
               	andq	%rax, %rcx
               	movabsq	$0x7ff0000000000000, %r11 # imm = 0x7FF0000000000000
               	cmpq	%r11, %rcx
               	jne	<addr>
               	movabsq	$0xfffffffffffff, %rcx  # imm = 0xFFFFFFFFFFFFF
               	andq	%rax, %rcx
               	testq	%rcx, %rcx
               	je	<addr>
               	movabsq	$0x3ff0000000000000, %rax # imm = 0x3FF0000000000000
               	vmovq	%rax, %xmm7
               	movq	<rip>, %rax # <addr>
               	movq	%rax, %rcx
               	shrq	$0xc, %rcx
               	xorq	%rcx, %rax
               	movq	%rax, %rcx
               	shlq	$0x19, %rcx
               	xorq	%rcx, %rax
               	movq	%rax, %rcx
               	shrq	$0x1b, %rcx
               	xorq	%rcx, %rax
               	movq	%rax, <rip> # <addr>
               	movabsq	$-0x61c8864680b583eb, %rcx # imm = 0x9E3779B97F4A7C15
               	imulq	%rax, %rcx
               	movq	%rcx, %rdx
               	shrq	$0x3c, %rdx
               	cmpl	$0x5, %edx
               	jae	<addr>
               	leaq	<rip>, %rdx # <addr>
               	shrq	$0x20, %rcx
               	movq	%rcx, %rax
               	shrq	%rax
               	imulq	$0x66666667, %rax, %rax # imm = 0x66666667
               	shrq	$0x21, %rax
               	imulq	$0xa, %rax, %rax
               	subq	%rax, %rcx
               	movq	(%rdx,%rcx,8), %rax
               	movabsq	$0x7ff0000000000000, %rcx # imm = 0x7FF0000000000000
               	andq	%rax, %rcx
               	movabsq	$0x7ff0000000000000, %r11 # imm = 0x7FF0000000000000
               	cmpq	%r11, %rcx
               	jne	<addr>
               	movabsq	$0xfffffffffffff, %rcx  # imm = 0xFFFFFFFFFFFFF
               	andq	%rax, %rcx
               	testq	%rcx, %rcx
               	je	<addr>
               	movabsq	$0x3ff0000000000000, %rax # imm = 0x3FF0000000000000
               	vmovq	%rax, %xmm8
               	movq	<rip>, %rax # <addr>
               	movq	%rax, %rcx
               	shrq	$0xc, %rcx
               	xorq	%rcx, %rax
               	movq	%rax, %rcx
               	shlq	$0x19, %rcx
               	xorq	%rcx, %rax
               	movq	%rax, %rcx
               	shrq	$0x1b, %rcx
               	xorq	%rcx, %rax
               	movq	%rax, <rip> # <addr>
               	movabsq	$-0x61c8864680b583eb, %rcx # imm = 0x9E3779B97F4A7C15
               	imulq	%rax, %rcx
               	movq	%rcx, %rdx
               	shrq	$0x3c, %rdx
               	cmpl	$0x5, %edx
               	jae	<addr>
               	leaq	<rip>, %rdx # <addr>
               	shrq	$0x20, %rcx
               	movq	%rcx, %rax
               	shrq	%rax
               	imulq	$0x66666667, %rax, %rax # imm = 0x66666667
               	shrq	$0x21, %rax
               	imulq	$0xa, %rax, %rax
               	subq	%rax, %rcx
               	movq	(%rdx,%rcx,8), %rax
               	movabsq	$0x7ff0000000000000, %rcx # imm = 0x7FF0000000000000
               	andq	%rax, %rcx
               	movabsq	$0x7ff0000000000000, %r11 # imm = 0x7FF0000000000000
               	cmpq	%r11, %rcx
               	jne	<addr>
               	movabsq	$0xfffffffffffff, %rcx  # imm = 0xFFFFFFFFFFFFF
               	andq	%rax, %rcx
               	testq	%rcx, %rcx
               	je	<addr>
               	movabsq	$0x3ff0000000000000, %rax # imm = 0x3FF0000000000000
               	vmovq	%rax, %xmm9
               	vunpcklpd	%xmm9, %xmm6, %xmm6 # xmm6 = xmm6[0],xmm9[0]
               	vinserti128	$0x1, %xmm6, %ymm3, %ymm3
               	movq	<rip>, %rax # <addr>
               	movq	%rax, %rcx
               	shrq	$0xc, %rcx
               	xorq	%rcx, %rax
               	movq	%rax, %rcx
               	shlq	$0x19, %rcx
               	xorq	%rcx, %rax
               	movq	%rax, %rcx
               	shrq	$0x1b, %rcx
               	xorq	%rcx, %rax
               	movq	%rax, <rip> # <addr>
               	movabsq	$-0x61c8864680b583eb, %rcx # imm = 0x9E3779B97F4A7C15
               	imulq	%rax, %rcx
               	movq	%rcx, %rdx
               	shrq	$0x3c, %rdx
               	cmpl	$0x5, %edx
               	jae	<addr>
               	leaq	<rip>, %rdx # <addr>
               	shrq	$0x20, %rcx
               	movq	%rcx, %rax
               	shrq	%rax
               	imulq	$0x66666667, %rax, %rax # imm = 0x66666667
               	shrq	$0x21, %rax
               	imulq	$0xa, %rax, %rax
               	subq	%rax, %rcx
               	movq	(%rdx,%rcx,8), %rax
               	movabsq	$0x7ff0000000000000, %rcx # imm = 0x7FF0000000000000
               	andq	%rax, %rcx
               	movabsq	$0x7ff0000000000000, %r11 # imm = 0x7FF0000000000000
               	cmpq	%r11, %rcx
               	jne	<addr>
               	movabsq	$0xfffffffffffff, %rcx  # imm = 0xFFFFFFFFFFFFF
               	andq	%rax, %rcx
               	testq	%rcx, %rcx
               	je	<addr>
               	movabsq	$0x3ff0000000000000, %rax # imm = 0x3FF0000000000000
               	vmovq	%rax, %xmm6
               	vunpcklpd	%xmm6, %xmm7, %xmm6 # xmm6 = xmm7[0],xmm6[0]
               	vinserti128	$0x1, %xmm6, %ymm4, %ymm4
               	movq	<rip>, %rax # <addr>
               	movq	%rax, %rcx
               	shrq	$0xc, %rcx
               	xorq	%rcx, %rax
               	movq	%rax, %rcx
               	shlq	$0x19, %rcx
               	xorq	%rcx, %rax
               	movq	%rax, %rcx
               	shrq	$0x1b, %rcx
               	xorq	%rcx, %rax
               	movq	%rax, <rip> # <addr>
               	movabsq	$-0x61c8864680b583eb, %rcx # imm = 0x9E3779B97F4A7C15
               	imulq	%rax, %rcx
               	movq	%rcx, %rdx
               	shrq	$0x3c, %rdx
               	cmpl	$0x5, %edx
               	jae	<addr>
               	leaq	<rip>, %rdx # <addr>
               	shrq	$0x20, %rcx
               	movq	%rcx, %rax
               	shrq	%rax
               	imulq	$0x66666667, %rax, %rax # imm = 0x66666667
               	shrq	$0x21, %rax
               	imulq	$0xa, %rax, %rax
               	subq	%rax, %rcx
               	movq	(%rdx,%rcx,8), %rax
               	movabsq	$0x7ff0000000000000, %rcx # imm = 0x7FF0000000000000
               	andq	%rax, %rcx
               	movabsq	$0x7ff0000000000000, %r11 # imm = 0x7FF0000000000000
               	cmpq	%r11, %rcx
               	jne	<addr>
               	movabsq	$0xfffffffffffff, %rcx  # imm = 0xFFFFFFFFFFFFF
               	andq	%rax, %rcx
               	testq	%rcx, %rcx
               	je	<addr>
               	movabsq	$0x3ff0000000000000, %rax # imm = 0x3FF0000000000000
               	jmp	<addr>
               	movq	%rax, %rcx
               	shrq	$0xc, %rcx
               	xorq	%rcx, %rax
               	movq	%rax, %rcx
               	shlq	$0x19, %rcx
               	xorq	%rcx, %rax
               	movq	%rax, %rcx
               	shrq	$0x1b, %rcx
               	xorq	%rcx, %rax
               	movq	%rax, <rip> # <addr>
               	movabsq	$-0x61c8864680b583eb, %r11 # imm = 0x9E3779B97F4A7C15
               	imulq	%r11, %rax
               	jmp	<addr>
               	movq	%rax, %rcx
               	shrq	$0xc, %rcx
               	xorq	%rcx, %rax
               	movq	%rax, %rcx
               	shlq	$0x19, %rcx
               	xorq	%rcx, %rax
               	movq	%rax, %rcx
               	shrq	$0x1b, %rcx
               	xorq	%rcx, %rax
               	movq	%rax, <rip> # <addr>
               	movabsq	$-0x61c8864680b583eb, %r11 # imm = 0x9E3779B97F4A7C15
               	imulq	%r11, %rax
               	jmp	<addr>
               	movq	%rax, %rcx
               	shrq	$0xc, %rcx
               	xorq	%rcx, %rax
               	movq	%rax, %rcx
               	shlq	$0x19, %rcx
               	xorq	%rcx, %rax
               	movq	%rax, %rcx
               	shrq	$0x1b, %rcx
               	xorq	%rcx, %rax
               	movq	%rax, <rip> # <addr>
               	movabsq	$-0x61c8864680b583eb, %r11 # imm = 0x9E3779B97F4A7C15
               	imulq	%r11, %rax
               	jmp	<addr>
               	movq	%rax, %rcx
               	shrq	$0xc, %rcx
               	xorq	%rcx, %rax
               	movq	%rax, %rcx
               	shlq	$0x19, %rcx
               	xorq	%rcx, %rax
               	movq	%rax, %rcx
               	shrq	$0x1b, %rcx
               	xorq	%rcx, %rax
               	movq	%rax, <rip> # <addr>
               	movabsq	$-0x61c8864680b583eb, %r11 # imm = 0x9E3779B97F4A7C15
               	imulq	%r11, %rax
               	jmp	<addr>
               	movq	%rax, %rcx
               	shrq	$0xc, %rcx
               	xorq	%rcx, %rax
               	movq	%rax, %rcx
               	shlq	$0x19, %rcx
               	xorq	%rcx, %rax
               	movq	%rax, %rcx
               	shrq	$0x1b, %rcx
               	xorq	%rcx, %rax
               	movq	%rax, <rip> # <addr>
               	movabsq	$-0x61c8864680b583eb, %r11 # imm = 0x9E3779B97F4A7C15
               	imulq	%r11, %rax
               	jmp	<addr>
               	movq	%rax, %rcx
               	shrq	$0xc, %rcx
               	xorq	%rcx, %rax
               	movq	%rax, %rcx
               	shlq	$0x19, %rcx
               	xorq	%rcx, %rax
               	movq	%rax, %rcx
               	shrq	$0x1b, %rcx
               	xorq	%rcx, %rax
               	movq	%rax, <rip> # <addr>
               	movabsq	$-0x61c8864680b583eb, %r11 # imm = 0x9E3779B97F4A7C15
               	imulq	%r11, %rax
               	jmp	<addr>
               	movq	%rax, %rcx
               	shrq	$0xc, %rcx
               	xorq	%rcx, %rax
               	movq	%rax, %rcx
               	shlq	$0x19, %rcx
               	xorq	%rcx, %rax
               	movq	%rax, %rcx
               	shrq	$0x1b, %rcx
               	xorq	%rcx, %rax
               	movq	%rax, <rip> # <addr>
               	movabsq	$-0x61c8864680b583eb, %r11 # imm = 0x9E3779B97F4A7C15
               	imulq	%r11, %rax
               	jmp	<addr>
               	movq	%rax, %rcx
               	shrq	$0xc, %rcx
               	xorq	%rcx, %rax
               	movq	%rax, %rcx
               	shlq	$0x19, %rcx
               	xorq	%rcx, %rax
               	movq	%rax, %rcx
               	shrq	$0x1b, %rcx
               	xorq	%rcx, %rax
               	movq	%rax, <rip> # <addr>
               	movabsq	$-0x61c8864680b583eb, %r11 # imm = 0x9E3779B97F4A7C15
               	imulq	%r11, %rax
               	jmp	<addr>
               	movq	%rax, %rcx
               	shrq	$0xc, %rcx
               	xorq	%rcx, %rax
               	movq	%rax, %rcx
               	shlq	$0x19, %rcx
               	xorq	%rcx, %rax
               	movq	%rax, %rcx
               	shrq	$0x1b, %rcx
               	xorq	%rcx, %rax
               	movq	%rax, <rip> # <addr>
               	movabsq	$-0x61c8864680b583eb, %r11 # imm = 0x9E3779B97F4A7C15
               	imulq	%r11, %rax
               	jmp	<addr>
               	movq	%rax, %rcx
               	shrq	$0xc, %rcx
               	xorq	%rcx, %rax
               	movq	%rax, %rcx
               	shlq	$0x19, %rcx
               	xorq	%rcx, %rax
               	movq	%rax, %rcx
               	shrq	$0x1b, %rcx
               	xorq	%rcx, %rax
               	movq	%rax, <rip> # <addr>
               	movabsq	$-0x61c8864680b583eb, %r11 # imm = 0x9E3779B97F4A7C15
               	imulq	%r11, %rax
               	jmp	<addr>
               	movq	%rax, %rcx
               	shrq	$0xc, %rcx
               	xorq	%rcx, %rax
               	movq	%rax, %rcx
               	shlq	$0x19, %rcx
               	xorq	%rcx, %rax
               	movq	%rax, %rcx
               	shrq	$0x1b, %rcx
               	xorq	%rcx, %rax
               	movq	%rax, <rip> # <addr>
               	movabsq	$-0x61c8864680b583eb, %r11 # imm = 0x9E3779B97F4A7C15
               	imulq	%r11, %rax
               	jmp	<addr>
               	movq	%rax, %rcx
               	shrq	$0xc, %rcx
               	xorq	%rcx, %rax
               	movq	%rax, %rcx
               	shlq	$0x19, %rcx
               	xorq	%rcx, %rax
               	movq	%rax, %rcx
               	shrq	$0x1b, %rcx
               	xorq	%rcx, %rax
               	movq	%rax, <rip> # <addr>
               	movabsq	$-0x61c8864680b583eb, %r11 # imm = 0x9E3779B97F4A7C15
               	imulq	%r11, %rax
               	jmp	<addr>
               	shrq	$0x10, %rax
               	jmp	<addr>
               	shrq	$0x10, %rax
               	jmp	<addr>
               	shrq	$0x10, %rax
               	jmp	<addr>
               	shrq	$0x10, %rax
               	jmp	<addr>
               	shrq	$0x10, %rax
               	jmp	<addr>
               	shrq	$0x10, %rax
               	jmp	<addr>
               	shrq	$0x10, %rax
               	nopl	(%rax,%rax)
               	jmp	<addr>
               	shrq	$0x10, %rax
               	jmp	<addr>
               	shrq	$0x10, %rax
               	jmp	<addr>
               	shrq	$0x10, %rax
               	nopl	(%rax,%rax)
               	jmp	<addr>
               	shrq	$0x10, %rax
               	jmp	<addr>
               	shrq	$0x10, %rax
               	jmp	<addr>
               	shrq	$0x10, %rax
               	nopl	(%rax,%rax)
               	jmp	<addr>
               	shrq	$0x10, %rax
               	jmp	<addr>
               	shrq	$0x10, %rax
               	jmp	<addr>
               	shrq	$0x10, %rax
               	nopl	(%rax,%rax)
               	jmp	<addr>
               	shrq	$0x10, %rax
               	jmp	<addr>
               	shrq	$0x10, %rax
               	jmp	<addr>
               	shrq	$0x10, %rax
               	nopl	(%rax,%rax)
               	jmp	<addr>
               	shrq	$0x10, %rax
               	jmp	<addr>
               	shrq	$0x10, %rax
               	jmp	<addr>
               	shrq	$0x10, %rax
               	nopl	(%rax,%rax)
               	jmp	<addr>
               	shrq	$0x10, %rax
               	jmp	<addr>
               	shrq	$0x10, %rax
               	jmp	<addr>
               	movq	%rax, %rcx
               	shrq	$0xc, %rcx
               	xorq	%rcx, %rax
               	movq	%rax, %rcx
               	shlq	$0x19, %rcx
               	xorq	%rcx, %rax
               	movq	%rax, %rcx
               	shrq	$0x1b, %rcx
               	xorq	%rcx, %rax
               	movq	%rax, <rip> # <addr>
               	movabsq	$-0x61c8864680b583eb, %r11 # imm = 0x9E3779B97F4A7C15
               	imulq	%r11, %rax
               	jmp	<addr>
               	movq	%rax, %rcx
               	shrq	$0xc, %rcx
               	xorq	%rcx, %rax
               	movq	%rax, %rcx
               	shlq	$0x19, %rcx
               	xorq	%rcx, %rax
               	movq	%rax, %rcx
               	shrq	$0x1b, %rcx
               	xorq	%rcx, %rax
               	movq	%rax, <rip> # <addr>
               	movabsq	$-0x61c8864680b583eb, %r11 # imm = 0x9E3779B97F4A7C15
               	imulq	%r11, %rax
               	jmp	<addr>
               	movq	%rax, %rcx
               	shrq	$0xc, %rcx
               	xorq	%rcx, %rax
               	movq	%rax, %rcx
               	shlq	$0x19, %rcx
               	xorq	%rcx, %rax
               	movq	%rax, %rcx
               	shrq	$0x1b, %rcx
               	xorq	%rcx, %rax
               	movq	%rax, <rip> # <addr>
               	movabsq	$-0x61c8864680b583eb, %r11 # imm = 0x9E3779B97F4A7C15
               	imulq	%r11, %rax
               	jmp	<addr>
               	movq	%rax, %rcx
               	shrq	$0xc, %rcx
               	xorq	%rcx, %rax
               	movq	%rax, %rcx
               	shlq	$0x19, %rcx
               	xorq	%rcx, %rax
               	movq	%rax, %rcx
               	shrq	$0x1b, %rcx
               	xorq	%rcx, %rax
               	movq	%rax, <rip> # <addr>
               	movabsq	$-0x61c8864680b583eb, %r11 # imm = 0x9E3779B97F4A7C15
               	imulq	%r11, %rax
               	jmp	<addr>
               	movq	%rax, %rcx
               	shrq	$0xc, %rcx
               	xorq	%rcx, %rax
               	movq	%rax, %rcx
               	shlq	$0x19, %rcx
               	xorq	%rcx, %rax
               	movq	%rax, %rcx
               	shrq	$0x1b, %rcx
               	xorq	%rcx, %rax
               	movq	%rax, <rip> # <addr>
               	movabsq	$-0x61c8864680b583eb, %r11 # imm = 0x9E3779B97F4A7C15
               	imulq	%r11, %rax
               	jmp	<addr>
               	movq	%rax, %rcx
               	shrq	$0xc, %rcx
               	xorq	%rcx, %rax
               	movq	%rax, %rcx
               	shlq	$0x19, %rcx
               	xorq	%rcx, %rax
               	movq	%rax, %rcx
               	shrq	$0x1b, %rcx
               	xorq	%rcx, %rax
               	movq	%rax, <rip> # <addr>
               	movabsq	$-0x61c8864680b583eb, %r11 # imm = 0x9E3779B97F4A7C15
               	imulq	%r11, %rax
               	jmp	<addr>
               	movq	%rax, %rcx
               	shrq	$0xc, %rcx
               	xorq	%rcx, %rax
               	movq	%rax, %rcx
               	shlq	$0x19, %rcx
               	xorq	%rcx, %rax
               	movq	%rax, %rcx
               	shrq	$0x1b, %rcx
               	xorq	%rcx, %rax
               	movq	%rax, <rip> # <addr>
               	movabsq	$-0x61c8864680b583eb, %r11 # imm = 0x9E3779B97F4A7C15
               	imulq	%r11, %rax
               	jmp	<addr>
               	movq	%rax, %rcx
               	shrq	$0xc, %rcx
               	xorq	%rcx, %rax
               	movq	%rax, %rcx
               	shlq	$0x19, %rcx
               	xorq	%rcx, %rax
               	movq	%rax, %rcx
               	shrq	$0x1b, %rcx
               	xorq	%rcx, %rax
               	movq	%rax, <rip> # <addr>
               	movabsq	$-0x61c8864680b583eb, %r11 # imm = 0x9E3779B97F4A7C15
               	imulq	%r11, %rax
               	jmp	<addr>
               	shrq	$0x10, %rax
               	nopl	(%rax,%rax)
               	jmp	<addr>
               	shrq	$0x10, %rax
               	jmp	<addr>
               	shrq	$0x10, %rax
               	jmp	<addr>
               	shrq	$0x10, %rax
               	nopl	(%rax,%rax)
               	jmp	<addr>
               	shrq	$0x10, %rax
               	jmp	<addr>
               	shrq	$0x10, %rax
               	jmp	<addr>
               	shrq	$0x10, %rax
               	nopl	(%rax,%rax)
               	jmp	<addr>
               	shrq	$0x10, %rax
               	jmp	<addr>
               	shrq	$0x10, %rax
               	jmp	<addr>
               	shrq	$0x10, %rax
               	nopl	(%rax,%rax)
               	jmp	<addr>
               	shrq	$0x10, %rax
               	jmp	<addr>
               	shrq	$0x10, %rax
               	jmp	<addr>
               	shrq	$0x10, %rax
               	nopl	(%rax,%rax)
               	jmp	<addr>
               	shrq	$0x10, %rax
               	jmp	<addr>
               	shrq	$0x10, %rax
               	jmp	<addr>
               	shrq	$0x10, %rax
               	nopl	(%rax,%rax)
               	jmp	<addr>
               	incq	%rbp
               	cmpl	$0x4, %ebp
               	jl	<addr>
               	xorl	%edi, %edi
               	callq	<addr>
               	xorl	%eax, %eax
               	movq	<rip>, %rcx # <addr>
               	movabsq	$-0x2df3754bb839cc40, %r11 # imm = 0xD20C8AB447C633C0
               	cmpq	%r11, %rcx
               	je	<addr>
               	incl	%eax
               	popq	%rbx
               	popq	%rbp
               	addq	$0x18, %rsp
               	retq
               	movl	$0x1, %ecx
               	movq	<rip>, %rdx # <addr>
               	movabsq	$0x74ccbd3f6dc406f9, %r11 # imm = 0x74CCBD3F6DC406F9
               	cmpq	%r11, %rdx
               	je	<addr>
               	movq	%rcx, %rax
               	jmp	<addr>
               	movl	$0x2, %ecx
               	movq	<rip>, %rdx # <addr>
               	movabsq	$0x1109575788509c5, %r11 # imm = 0x1109575788509C5
               	cmpq	%r11, %rdx
               	je	<addr>
               	movq	%rcx, %rax
               	jmp	<addr>
               	movl	$0x3, %ecx
               	movq	<rip>, %rdx # <addr>
               	movabsq	$0x22e32b377fe2c5f9, %r11 # imm = 0x22E32B377FE2C5F9
               	cmpq	%r11, %rdx
               	je	<addr>
               	movq	%rcx, %rax
               	jmp	<addr>
               	movl	$0x4, %ecx
               	movq	<rip>, %rdx # <addr>
               	movabsq	$0x643ff85c67bfe70e, %r11 # imm = 0x643FF85C67BFE70E
               	cmpq	%r11, %rdx
               	je	<addr>
               	movq	%rcx, %rax
               	jmp	<addr>
               	movl	$0x5, %ecx
               	movq	<rip>, %rdx # <addr>
               	movabsq	$0x1399ba70a23f6f3f, %r11 # imm = 0x1399BA70A23F6F3F
               	cmpq	%r11, %rdx
               	je	<addr>
               	movq	%rcx, %rax
               	jmp	<addr>
               	movl	$0x6, %ecx
               	movq	<rip>, %rdx # <addr>
               	movabsq	$-0x59fced26f1c647c3, %r11 # imm = 0xA60312D90E39B83D
               	cmpq	%r11, %rdx
               	je	<addr>
               	movq	%rcx, %rax
               	jmp	<addr>
               	movl	$0x7, %ecx
               	movq	<rip>, %rdx # <addr>
               	movabsq	$-0x65ee5915fc0be271, %r11 # imm = 0x9A11A6EA03F41D8F
               	cmpq	%r11, %rdx
               	je	<addr>
               	movq	%rcx, %rax
               	jmp	<addr>
               	popq	%rbx
               	popq	%rbp
               	addq	$0x18, %rsp
               	retq
