
avx2_permutes_shifts_and_products_follow_the_sdm.x64:	file format elf64-x86-64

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

<round_of>:
               	pushq	%rbp
               	movq	%rsp, %rbp
               	subq	$0x60, %rsp
               	subq	$0x20, %rsp
               	andq	$-0x20, %rsp
               	movabsq	$0x2545f4914f6cdd1d, %rsi # imm = 0x2545F4914F6CDD1D
               	leaq	<rip>, %r8 # <addr>
               	xorl	%ecx, %ecx
               	jmp	<addr>
               	movb	%al, -0x40(%rbp,%rcx)
               	incq	%rcx
               	cmpl	$0x20, %ecx
               	jge	<addr>
               	movq	<rip>, %rax # <addr>
               	movq	%rax, %rdi
               	shrq	$0xc, %rdi
               	xorq	%rdi, %rax
               	movq	%rax, %rdi
               	shlq	$0x19, %rdi
               	xorq	%rdi, %rax
               	movq	%rax, %rdi
               	shrq	$0x1b, %rdi
               	xorq	%rdi, %rax
               	movq	%rax, <rip> # <addr>
               	imulq	%rsi, %rax
               	movq	%rax, %rdi
               	shrq	$0x3c, %rdi
               	cmpl	$0x4, %edi
               	jae	<addr>
               	shrq	$0x3a, %rax
               	andq	$0x3, %rax
               	movzbq	(%r8,%rax), %rax
               	jmp	<addr>
               	shrq	$0x18, %rax
               	andl	$0xff, %eax
               	jmp	<addr>
               	movabsq	$0x2545f4914f6cdd1d, %rsi # imm = 0x2545F4914F6CDD1D
               	leaq	<rip>, %r8 # <addr>
               	xorl	%ecx, %ecx
               	jmp	<addr>
               	movb	%al, -0x20(%rbp,%rcx)
               	incq	%rcx
               	cmpl	$0x20, %ecx
               	jge	<addr>
               	movq	<rip>, %rax # <addr>
               	movq	%rax, %rdi
               	shrq	$0xc, %rdi
               	xorq	%rdi, %rax
               	movq	%rax, %rdi
               	shlq	$0x19, %rdi
               	xorq	%rdi, %rax
               	movq	%rax, %rdi
               	shrq	$0x1b, %rdi
               	xorq	%rdi, %rax
               	movq	%rax, <rip> # <addr>
               	imulq	%rsi, %rax
               	movq	%rax, %rdi
               	shrq	$0x3c, %rdi
               	cmpl	$0x4, %edi
               	jae	<addr>
               	shrq	$0x3a, %rax
               	andq	$0x3, %rax
               	movzbq	(%r8,%rax), %rax
               	jmp	<addr>
               	shrq	$0x18, %rax
               	andl	$0xff, %eax
               	jmp	<addr>
               	movabsq	$0x2545f4914f6cdd1d, %rsi # imm = 0x2545F4914F6CDD1D
               	leaq	<rip>, %r8 # <addr>
               	xorl	%ecx, %ecx
               	jmp	<addr>
               	movb	%al, %cs:-0x60(%rbp,%rcx)
               	incq	%rcx
               	cmpl	$0x10, %ecx
               	jge	<addr>
               	movq	<rip>, %rax # <addr>
               	movq	%rax, %rdi
               	shrq	$0xc, %rdi
               	xorq	%rdi, %rax
               	movq	%rax, %rdi
               	shlq	$0x19, %rdi
               	xorq	%rdi, %rax
               	movq	%rax, %rdi
               	shrq	$0x1b, %rdi
               	xorq	%rdi, %rax
               	movq	%rax, <rip> # <addr>
               	imulq	%rsi, %rax
               	movq	%rax, %rdi
               	shrq	$0x3c, %rdi
               	cmpl	$0x4, %edi
               	jae	<addr>
               	shrq	$0x3a, %rax
               	andq	$0x3, %rax
               	movzbq	(%r8,%rax), %rax
               	jmp	<addr>
               	shrq	$0x18, %rax
               	andl	$0xff, %eax
               	jmp	<addr>
               	movabsq	$0x2545f4914f6cdd1d, %rsi # imm = 0x2545F4914F6CDD1D
               	leaq	<rip>, %r8 # <addr>
               	xorl	%ecx, %ecx
               	jmp	<addr>
               	movb	%al, %cs:-0x50(%rbp,%rcx)
               	incq	%rcx
               	cmpl	$0x10, %ecx
               	jge	<addr>
               	movq	<rip>, %rax # <addr>
               	movq	%rax, %rdi
               	shrq	$0xc, %rdi
               	xorq	%rdi, %rax
               	movq	%rax, %rdi
               	shlq	$0x19, %rdi
               	xorq	%rdi, %rax
               	movq	%rax, %rdi
               	shrq	$0x1b, %rdi
               	xorq	%rdi, %rax
               	movq	%rax, <rip> # <addr>
               	imulq	%rsi, %rax
               	movq	%rax, %rdi
               	shrq	$0x3c, %rdi
               	cmpl	$0x4, %edi
               	jae	<addr>
               	shrq	$0x3a, %rax
               	andq	$0x3, %rax
               	movzbq	(%r8,%rax), %rax
               	jmp	<addr>
               	shrq	$0x18, %rax
               	andl	$0xff, %eax
               	jmp	<addr>
               	vmovups	-0x40(%rbp), %ymm0
               	leaq	-0x20(%rbp), %rax
               	vmovups	-0x20(%rbp), %ymm1
               	vmovups	-0x60(%rbp), %xmm2
               	vmovups	-0x50(%rbp), %xmm3
               	leaq	-0x58(%rbp), %rcx
               	movl	(%rax), %r10d
               	movl	%r10d, (%rcx)
               	leaq	-0x48(%rbp), %rcx
               	addq	$0x8, %rax
               	movq	(%rax), %r10
               	movq	%r10, (%rcx)
               	vmovdqa	%xmm2, %xmm4
               	vinserti128	$0x1, %xmm2, %ymm4, %ymm4
               	vmovups	%ymm4, (%rsp)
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
               	vmovdqa	%xmm3, %xmm3
               	vinserti128	$0x1, %xmm2, %ymm3, %ymm3
               	vmovups	%ymm3, (%rsp)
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
               	vmovdqa	%xmm2, %xmm2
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
               	vpcmpgtd	%ymm1, %ymm0, %ymm2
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
               	vpcmpgtq	%ymm1, %ymm0, %ymm2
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
               	vpextrb	$0x0, %xmm0, %eax
               	movslq	%eax, %rax
               	movq	%rax, -0x8(%rbp)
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
               	movzbq	-0x4(%rbp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	-0x3(%rbp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	-0x2(%rbp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	-0x1(%rbp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movq	%rax, <rip> # <addr>
               	vextracti128	$0x1, %ymm0, %xmm2
               	vpextrb	$0x1, %xmm2, %eax
               	movslq	%eax, %rax
               	movq	%rax, -0x8(%rbp)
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
               	movzbq	-0x4(%rbp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	-0x3(%rbp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	-0x2(%rbp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	-0x1(%rbp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movq	%rax, <rip> # <addr>
               	vextracti128	$0x1, %ymm0, %xmm2
               	vpextrb	$0xf, %xmm2, %eax
               	movslq	%eax, %rax
               	movq	%rax, -0x8(%rbp)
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
               	movzbq	-0x4(%rbp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	-0x3(%rbp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	-0x2(%rbp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	-0x1(%rbp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movq	%rax, <rip> # <addr>
               	vpextrd	$0x2, %xmm0, %eax
               	movslq	%eax, %rax
               	movslq	%eax, %rax
               	movq	%rax, -0x8(%rbp)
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
               	movzbq	-0x4(%rbp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	-0x3(%rbp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	-0x2(%rbp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	-0x1(%rbp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movq	%rax, <rip> # <addr>
               	vextracti128	$0x1, %ymm0, %xmm2
               	vpextrd	$0x3, %xmm2, %eax
               	movslq	%eax, %rax
               	movslq	%eax, %rax
               	movq	%rax, -0x8(%rbp)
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
               	movzbq	-0x4(%rbp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	-0x3(%rbp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	-0x2(%rbp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	-0x1(%rbp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movq	%rax, <rip> # <addr>
               	vpextrq	$0x1, %xmm0, %rax
               	movq	%rax, -0x8(%rbp)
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
               	movzbq	-0x4(%rbp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	-0x3(%rbp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	-0x2(%rbp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	-0x1(%rbp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movq	%rax, <rip> # <addr>
               	vextracti128	$0x1, %ymm0, %xmm2
               	vpextrq	$0x1, %xmm2, %rax
               	movq	%rax, -0x8(%rbp)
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
               	movzbq	-0x4(%rbp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	-0x3(%rbp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	-0x2(%rbp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movzbq	-0x1(%rbp), %rcx
               	xorq	%rcx, %rax
               	movabsq	$0x100000001b3, %r11    # imm = 0x100000001B3
               	imulq	%r11, %rax
               	movq	%rax, <rip> # <addr>
               	movl	-0x58(%rbp), %eax
               	vmovdqa	%xmm0, %xmm2
               	vpinsrb	$0x5, %eax, %xmm2, %xmm2
               	vinserti128	$0x0, %xmm2, %ymm0, %ymm2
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
               	movl	-0x58(%rbp), %eax
               	vextracti128	$0x1, %ymm0, %xmm2
               	vpinsrb	$0xe, %eax, %xmm2, %xmm2
               	vinserti128	$0x1, %xmm2, %ymm0, %ymm2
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
               	movl	-0x58(%rbp), %eax
               	vextracti128	$0x1, %ymm0, %xmm2
               	vpinsrd	$0x2, %eax, %xmm2, %xmm2
               	vinserti128	$0x1, %xmm2, %ymm0, %ymm2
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
               	movq	%cs:-0x48(%rbp), %rax
               	vextracti128	$0x1, %ymm0, %xmm2
               	vpinsrq	$0x0, %rax, %xmm2, %xmm2
               	vinserti128	$0x1, %xmm2, %ymm0, %ymm2
               	vmovups	%ymm2, (%rsp)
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
               	vpmaddwd	%ymm1, %ymm0, %ymm2
               	vmovups	%ymm2, (%rsp)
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
               	vpmaddubsw	%ymm1, %ymm0, %ymm2
               	vmovups	%ymm2, (%rsp)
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
               	vpmuludq	%ymm1, %ymm0, %ymm2
               	vmovups	%ymm2, (%rsp)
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
               	vmovd	%xmm0, %eax
               	vmovd	%xmm1, %ecx
               	imull	%ecx, %eax
               	vmovd	%eax, %xmm2
               	vpextrd	$0x1, %xmm0, %eax
               	vpextrd	$0x1, %xmm1, %edx
               	imull	%edx, %eax
               	vpinsrd	$0x1, %eax, %xmm2, %xmm2
               	vpextrd	$0x2, %xmm0, %eax
               	vpextrd	$0x2, %xmm1, %edx
               	imull	%edx, %eax
               	vpinsrd	$0x2, %eax, %xmm2, %xmm2
               	vpextrd	$0x3, %xmm0, %eax
               	vpextrd	$0x3, %xmm1, %edx
               	imull	%edx, %eax
               	vpinsrd	$0x3, %eax, %xmm2, %xmm2
               	vextracti128	$0x1, %ymm0, %xmm3
               	vmovd	%xmm3, %eax
               	vextracti128	$0x1, %ymm1, %xmm3
               	vmovd	%xmm3, %ecx
               	imull	%ecx, %eax
               	vmovd	%eax, %xmm3
               	vextracti128	$0x1, %ymm0, %xmm4
               	vpextrd	$0x1, %xmm4, %eax
               	vextracti128	$0x1, %ymm1, %xmm4
               	vpextrd	$0x1, %xmm4, %ecx
               	imull	%ecx, %eax
               	vpinsrd	$0x1, %eax, %xmm3, %xmm3
               	vextracti128	$0x1, %ymm0, %xmm4
               	vpextrd	$0x2, %xmm4, %eax
               	vextracti128	$0x1, %ymm1, %xmm4
               	vpextrd	$0x2, %xmm4, %ecx
               	imull	%ecx, %eax
               	vpinsrd	$0x2, %eax, %xmm3, %xmm3
               	vextracti128	$0x1, %ymm0, %xmm4
               	vpextrd	$0x3, %xmm4, %eax
               	vextracti128	$0x1, %ymm1, %xmm4
               	vpextrd	$0x3, %xmm4, %ecx
               	imull	%ecx, %eax
               	vpinsrd	$0x3, %eax, %xmm3, %xmm3
               	vinserti128	$0x1, %xmm3, %ymm2, %ymm2
               	vmovups	%ymm2, (%rsp)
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
               	vperm2i128	$0x0, %ymm1, %ymm0, %ymm2 # ymm2 = ymm0[0,1,0,1]
               	vmovups	%ymm2, (%rsp)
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
               	vperm2i128	$0x31, %ymm1, %ymm0, %ymm2 # ymm2 = ymm0[2,3],ymm1[2,3]
               	vmovups	%ymm2, (%rsp)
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
               	vperm2i128	$0x12, %ymm1, %ymm0, %ymm2 # ymm2 = ymm1[0,1],ymm0[2,3]
               	vmovups	%ymm2, (%rsp)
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
               	vperm2i128	$0x83, %ymm1, %ymm0, %ymm2 # ymm2 = ymm1[2,3],zero,zero
               	vmovups	%ymm2, (%rsp)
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
               	vperm2i128	$0x28, %ymm1, %ymm0, %ymm2 # ymm2 = zero,zero,ymm1[0,1]
               	vmovups	%ymm2, (%rsp)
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
               	vpermq	$0x1b, %ymm0, %ymm2     # ymm2 = ymm0[3,2,1,0]
               	vmovups	%ymm2, (%rsp)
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
               	vpermq	$0xd8, %ymm0, %ymm2     # ymm2 = ymm0[0,2,1,3]
               	vmovups	%ymm2, (%rsp)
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
               	vpermd	%ymm0, %ymm1, %ymm2
               	vmovups	%ymm2, (%rsp)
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
               	vpsadbw	%ymm1, %ymm0, %ymm2
               	vmovups	%ymm2, (%rsp)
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
               	vpshufb	%ymm1, %ymm0, %ymm2
               	vmovups	%ymm2, (%rsp)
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
               	vpslld	$0x0, %ymm0, %ymm2
               	vmovups	%ymm2, (%rsp)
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
               	vpslld	$0x7, %ymm0, %ymm2
               	vmovups	%ymm2, (%rsp)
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
               	vpslld	$0x1f, %ymm0, %ymm2
               	vmovups	%ymm2, (%rsp)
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
               	vpslld	$0x20, %ymm0, %ymm2
               	vmovups	%ymm2, (%rsp)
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
               	vpsllq	$0xd, %ymm0, %ymm2
               	vmovups	%ymm2, (%rsp)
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
               	vpsllq	$0x3f, %ymm0, %ymm2
               	vmovups	%ymm2, (%rsp)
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
               	vpsllq	$0x40, %ymm0, %ymm2
               	vmovups	%ymm2, (%rsp)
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
               	vpsrld	$0x5, %ymm0, %ymm2
               	vmovups	%ymm2, (%rsp)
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
               	vpsrld	$0x20, %ymm0, %ymm2
               	vmovups	%ymm2, (%rsp)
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
               	vpsrlq	$0x21, %ymm0, %ymm2
               	vmovups	%ymm2, (%rsp)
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
               	vpsrlq	$0x40, %ymm0, %ymm2
               	vmovups	%ymm2, (%rsp)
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
               	vpslldq	$0x0, %ymm0, %ymm2      # ymm2 = ymm0[0,1,2,3,4,5,6,7,8,9,10,11,12,13,14,15,16,17,18,19,20,21,22,23,24,25,26,27,28,29,30,31]
               	vmovups	%ymm2, (%rsp)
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
               	vpslldq	$0x3, %ymm0, %ymm2      # ymm2 = zero,zero,zero,ymm0[0,1,2,3,4,5,6,7,8,9,10,11,12],zero,zero,zero,ymm0[16,17,18,19,20,21,22,23,24,25,26,27,28]
               	vmovups	%ymm2, (%rsp)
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
               	vpslldq	$0xf, %ymm0, %ymm2      # ymm2 = zero,zero,zero,zero,zero,zero,zero,zero,zero,zero,zero,zero,zero,zero,zero,ymm0[0],zero,zero,zero,zero,zero,zero,zero,zero,zero,zero,zero,zero,zero,zero,zero,ymm0[16]
               	vmovups	%ymm2, (%rsp)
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
               	vpslldq	$0x10, %ymm0, %ymm2     # ymm2 = zero,zero,zero,zero,zero,zero,zero,zero,zero,zero,zero,zero,zero,zero,zero,zero,zero,zero,zero,zero,zero,zero,zero,zero,zero,zero,zero,zero,zero,zero,zero,zero
               	vmovups	%ymm2, (%rsp)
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
               	vpsrldq	$0x1, %ymm0, %ymm2      # ymm2 = ymm0[1,2,3,4,5,6,7,8,9,10,11,12,13,14,15],zero,ymm0[17,18,19,20,21,22,23,24,25,26,27,28,29,30,31],zero
               	vmovups	%ymm2, (%rsp)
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
               	vpsrldq	$0x9, %ymm0, %ymm2      # ymm2 = ymm0[9,10,11,12,13,14,15],zero,zero,zero,zero,zero,zero,zero,zero,zero,ymm0[25,26,27,28,29,30,31],zero,zero,zero,zero,zero,zero,zero,zero,zero
               	vmovups	%ymm2, (%rsp)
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
               	vpsrldq	$0x10, %ymm0, %ymm2     # ymm2 = zero,zero,zero,zero,zero,zero,zero,zero,zero,zero,zero,zero,zero,zero,zero,zero,zero,zero,zero,zero,zero,zero,zero,zero,zero,zero,zero,zero,zero,zero,zero,zero
               	vmovups	%ymm2, (%rsp)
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
               	vpsubusw	%ymm1, %ymm0, %ymm2
               	vmovups	%ymm2, (%rsp)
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
               	vpunpckldq	%ymm1, %ymm0, %ymm2 # ymm2 = ymm0[0],ymm1[0],ymm0[1],ymm1[1],ymm0[4],ymm1[4],ymm0[5],ymm1[5]
               	vmovups	%ymm2, (%rsp)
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
               	vpunpckhdq	%ymm1, %ymm0, %ymm2 # ymm2 = ymm0[2],ymm1[2],ymm0[3],ymm1[3],ymm0[6],ymm1[6],ymm0[7],ymm1[7]
               	vmovups	%ymm2, (%rsp)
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
               	vpunpcklqdq	%ymm1, %ymm0, %ymm2 # ymm2 = ymm0[0],ymm1[0],ymm0[2],ymm1[2]
               	vmovups	%ymm2, (%rsp)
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
               	vpunpckhqdq	%ymm1, %ymm0, %ymm0 # ymm0 = ymm0[1],ymm1[1],ymm0[3],ymm1[3]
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
               	movzbq	-0x3d(%rbp), %rax
               	vmovd	%eax, %xmm0
               	movl	$0x6, %eax
               	vpinsrd	$0x1, %eax, %xmm0, %xmm0
               	movq	$-0x80000000, %rax      # imm = 0x80000000
               	vpinsrd	$0x2, %eax, %xmm0, %xmm0
               	movl	$0x7fffffff, %eax       # imm = 0x7FFFFFFF
               	vpinsrd	$0x3, %eax, %xmm0, %xmm0
               	vmovq	<rip>, %xmm1 # <addr>
               	movq	$-0x2, %rax
               	vpinsrd	$0x1, %eax, %xmm1, %xmm1
               	movl	$0x1, %eax
               	vpinsrd	$0x2, %eax, %xmm1, %xmm1
               	movl	-0x58(%rbp), %eax
               	vpinsrd	$0x3, %eax, %xmm1, %xmm1
               	vinserti128	$0x1, %xmm1, %ymm0, %ymm0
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
               	movl	-0x58(%rbp), %eax
               	vmovd	%eax, %xmm0
               	movl	$0x1, %eax
               	vpinsrd	$0x1, %eax, %xmm0, %xmm0
               	movq	$-0x2, %rax
               	vpinsrd	$0x2, %eax, %xmm0, %xmm0
               	movl	$0x3, %eax
               	vpinsrd	$0x3, %eax, %xmm0, %xmm0
               	vmovq	<rip>, %xmm1 # <addr>
               	movq	$-0x80000000, %rax      # imm = 0x80000000
               	vpinsrd	$0x1, %eax, %xmm1, %xmm1
               	movl	$0x6, %eax
               	vpinsrd	$0x2, %eax, %xmm1, %xmm1
               	movzbq	-0x3d(%rbp), %rax
               	vpinsrd	$0x3, %eax, %xmm1, %xmm1
               	vinserti128	$0x1, %xmm1, %ymm0, %ymm0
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
               	movslq	-0x58(%rbp), %rax
               	vmovq	%rax, %xmm0
               	movl	$0x2, %eax
               	vpinsrq	$0x1, %rax, %xmm0, %xmm0
               	vmovq	<rip>, %xmm1 # <addr>
               	vmovsd	-0x48(%rbp), %xmm2
               	vunpcklpd	%xmm2, %xmm1, %xmm1 # xmm1 = xmm1[0],xmm2[0]
               	vinserti128	$0x1, %xmm1, %ymm0, %ymm0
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
               	vmovq	<rip>, %xmm0 # <addr>
               	movl	$0x1e, %ecx
               	vpinsrb	$0x1, %ecx, %xmm0, %xmm0
               	movl	$0x1d, %ecx
               	vpinsrb	$0x2, %ecx, %xmm0, %xmm0
               	movl	$0x1c, %ecx
               	vpinsrb	$0x3, %ecx, %xmm0, %xmm0
               	movl	$0x1b, %ecx
               	vpinsrb	$0x4, %ecx, %xmm0, %xmm0
               	movl	$0x1a, %ecx
               	vpinsrb	$0x5, %ecx, %xmm0, %xmm0
               	movl	$0x19, %ecx
               	vpinsrb	$0x6, %ecx, %xmm0, %xmm0
               	movl	$0x18, %ecx
               	vpinsrb	$0x7, %ecx, %xmm0, %xmm0
               	movl	$0x17, %ecx
               	vpinsrb	$0x8, %ecx, %xmm0, %xmm0
               	movl	$0x16, %ecx
               	vpinsrb	$0x9, %ecx, %xmm0, %xmm0
               	movl	$0x15, %ecx
               	vpinsrb	$0xa, %ecx, %xmm0, %xmm0
               	movl	$0x14, %ecx
               	vpinsrb	$0xb, %ecx, %xmm0, %xmm0
               	movl	$0x13, %ecx
               	vpinsrb	$0xc, %ecx, %xmm0, %xmm0
               	movl	$0x12, %ecx
               	vpinsrb	$0xd, %ecx, %xmm0, %xmm0
               	movl	$0x11, %ecx
               	vpinsrb	$0xe, %ecx, %xmm0, %xmm0
               	movl	$0x10, %ecx
               	vpinsrb	$0xf, %ecx, %xmm0, %xmm0
               	vmovq	<rip>, %xmm1 # <addr>
               	movl	$0xe, %eax
               	vpinsrb	$0x1, %eax, %xmm1, %xmm1
               	movl	$0xd, %eax
               	vpinsrb	$0x2, %eax, %xmm1, %xmm1
               	movl	$0xc, %eax
               	vpinsrb	$0x3, %eax, %xmm1, %xmm1
               	movl	$0xb, %eax
               	vpinsrb	$0x4, %eax, %xmm1, %xmm1
               	movl	$0xa, %eax
               	vpinsrb	$0x5, %eax, %xmm1, %xmm1
               	movl	$0x9, %eax
               	vpinsrb	$0x6, %eax, %xmm1, %xmm1
               	movl	$0x8, %eax
               	vpinsrb	$0x7, %eax, %xmm1, %xmm1
               	movl	$0x7, %eax
               	vpinsrb	$0x8, %eax, %xmm1, %xmm1
               	movl	$0x6, %eax
               	vpinsrb	$0x9, %eax, %xmm1, %xmm1
               	movl	$0x5, %eax
               	vpinsrb	$0xa, %eax, %xmm1, %xmm1
               	movl	$0x4, %eax
               	vpinsrb	$0xb, %eax, %xmm1, %xmm1
               	movl	$0x3, %eax
               	vpinsrb	$0xc, %eax, %xmm1, %xmm1
               	movl	$0x2, %eax
               	vpinsrb	$0xd, %eax, %xmm1, %xmm1
               	movl	$0x1, %eax
               	vpinsrb	$0xe, %eax, %xmm1, %xmm1
               	movzbq	-0x40(%rbp), %rax
               	vpinsrb	$0xf, %eax, %xmm1, %xmm1
               	vinserti128	$0x1, %xmm1, %ymm0, %ymm0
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
               	movzbq	-0x40(%rbp), %rax
               	vpinsrb	$0x0, %eax, %xmm0, %xmm0
               	movl	$0x1, %eax
               	vpinsrb	$0x1, %eax, %xmm0, %xmm0
               	movl	$0x2, %eax
               	vpinsrb	$0x2, %eax, %xmm0, %xmm0
               	movl	$0x3, %eax
               	vpinsrb	$0x3, %eax, %xmm0, %xmm0
               	movl	$0x4, %eax
               	vpinsrb	$0x4, %eax, %xmm0, %xmm0
               	movl	$0x5, %eax
               	vpinsrb	$0x5, %eax, %xmm0, %xmm0
               	movl	$0x6, %eax
               	vpinsrb	$0x6, %eax, %xmm0, %xmm0
               	movl	$0x7, %eax
               	vpinsrb	$0x7, %eax, %xmm0, %xmm0
               	movl	$0x8, %eax
               	vpinsrb	$0x8, %eax, %xmm0, %xmm0
               	movl	$0x9, %eax
               	vpinsrb	$0x9, %eax, %xmm0, %xmm0
               	movl	$0xa, %eax
               	vpinsrb	$0xa, %eax, %xmm0, %xmm0
               	movl	$0xb, %eax
               	vpinsrb	$0xb, %eax, %xmm0, %xmm0
               	movl	$0xc, %eax
               	vpinsrb	$0xc, %eax, %xmm0, %xmm0
               	movl	$0xd, %eax
               	vpinsrb	$0xd, %eax, %xmm0, %xmm0
               	movl	$0xe, %eax
               	vpinsrb	$0xe, %eax, %xmm0, %xmm0
               	movl	$0xf, %eax
               	vpinsrb	$0xf, %eax, %xmm0, %xmm0
               	vmovq	<rip>, %xmm1 # <addr>
               	movl	$0x11, %eax
               	vpinsrb	$0x1, %eax, %xmm1, %xmm1
               	movl	$0x12, %eax
               	vpinsrb	$0x2, %eax, %xmm1, %xmm1
               	movl	$0x13, %eax
               	vpinsrb	$0x3, %eax, %xmm1, %xmm1
               	movl	$0x14, %eax
               	vpinsrb	$0x4, %eax, %xmm1, %xmm1
               	movl	$0x15, %eax
               	vpinsrb	$0x5, %eax, %xmm1, %xmm1
               	movl	$0x16, %eax
               	vpinsrb	$0x6, %eax, %xmm1, %xmm1
               	movl	$0x17, %eax
               	vpinsrb	$0x7, %eax, %xmm1, %xmm1
               	movl	$0x18, %eax
               	vpinsrb	$0x8, %eax, %xmm1, %xmm1
               	movl	$0x19, %eax
               	vpinsrb	$0x9, %eax, %xmm1, %xmm1
               	movl	$0x1a, %eax
               	vpinsrb	$0xa, %eax, %xmm1, %xmm1
               	movl	$0x1b, %eax
               	vpinsrb	$0xb, %eax, %xmm1, %xmm1
               	movl	$0x1c, %eax
               	vpinsrb	$0xc, %eax, %xmm1, %xmm1
               	movl	$0x1d, %eax
               	vpinsrb	$0xd, %eax, %xmm1, %xmm1
               	movl	$0x1e, %eax
               	vpinsrb	$0xe, %eax, %xmm1, %xmm1
               	movq	$-0x80, %rax
               	vpinsrb	$0xf, %eax, %xmm1, %xmm1
               	vinserti128	$0x1, %xmm1, %ymm0, %ymm0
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
               	pushq	%rbx
               	movl	$0x14, %eax
               	leaq	<rip>, %rdx # <addr>
               	xorl	%ecx, %ecx
               	vpbroadcastq	<rip>, %ymm0 # <addr>
               	leaq	(%rdx,%rcx), %rsi
               	vmovups	%ymm0, (%rsi)
               	addq	$0x20, %rcx
               	cmpq	$0xa0, %rcx
               	jne	<addr>
               	vzeroupper
               	cmpl	$0x15, %eax
               	jge	<addr>
               	leaq	<rip>, %rcx # <addr>
               	movabsq	$-0x340d631b7bdddcdb, %rdx # imm = 0xCBF29CE484222325
               	movq	%rdx, (%rcx,%rax,8)
               	incq	%rax
               	cmpl	$0x15, %eax
               	jl	<addr>
               	xorl	%ebx, %ebx
               	callq	<addr>
               	incl	%ebx
               	cmpl	$0x190, %ebx            # imm = 0x190
               	jl	<addr>
               	xorl	%eax, %eax
               	leaq	<rip>, %rcx # <addr>
               	leaq	<rip>, %rdx # <addr>
               	movq	(%rdx,%rax,8), %rsi
               	cmpq	(%rcx,%rax,8), %rsi
               	jne	<addr>
               	incq	%rax
               	cmpl	$0x15, %eax
               	jl	<addr>
               	xorl	%eax, %eax
               	popq	%rbx
               	retq
               	incl	%eax
               	popq	%rbx
               	retq
