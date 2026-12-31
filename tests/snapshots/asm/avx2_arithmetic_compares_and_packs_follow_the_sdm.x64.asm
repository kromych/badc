
avx2_arithmetic_compares_and_packs_follow_the_sdm.x64:	file format elf64-x86-64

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

<check_products>:
               	subq	$0xd0, %rsp
               	pushq	%r14
               	pushq	%rbp
               	pushq	%rbx
               	xorl	%eax, %eax
               	movzbq	(%rdi,%rax), %rdx
               	movzbq	(%rsi,%rax), %r8
               	addq	%r8, %rdx
               	incq	%rdx
               	sarq	%rdx
               	movb	%dl, 0x20(%rsp,%rax)
               	movzbq	0x1(%rdi,%rax), %rdx
               	movzbq	0x1(%rsi,%rax), %r8
               	addq	%r8, %rdx
               	incq	%rdx
               	sarq	%rdx
               	movb	%dl, 0x21(%rsp,%rax)
               	movzbq	0x2(%rdi,%rax), %rdx
               	movzbq	0x2(%rsi,%rax), %r8
               	addq	%r8, %rdx
               	incq	%rdx
               	sarq	%rdx
               	movb	%dl, 0x22(%rsp,%rax)
               	movzbq	0x3(%rdi,%rax), %rdx
               	movzbq	0x3(%rsi,%rax), %r8
               	addq	%r8, %rdx
               	incq	%rdx
               	sarq	%rdx
               	movb	%dl, 0x23(%rsp,%rax)
               	addq	$0x4, %rax
               	cmpl	$0x20, %eax
               	jl	<addr>
               	xorl	%r8d, %r8d
               	movq	%r8, %rax
               	shlq	%rax
               	movzbq	0x1(%rdi,%rax), %r9
               	movq	%r9, %rcx
               	shlq	$0x8, %rcx
               	movzbq	(%rdi,%rax), %r11
               	orq	%r11, %rcx
               	movq	%rcx, %rdx
               	shrq	$0xf, %rdx
               	movq	%rcx, %r10
               	orq	$-0x10000, %r10         # imm = 0xFFFF0000
               	testq	%rdx, %rdx
               	cmovneq	%r10, %rcx
               	movzbq	0x1(%rsi,%rax), %r10
               	movq	%r10, %rdx
               	shlq	$0x8, %rdx
               	movzbq	(%rsi,%rax), %rbx
               	orq	%rbx, %rdx
               	movq	%rdx, %rbp
               	shrq	$0xf, %rbp
               	movq	%rdx, %r14
               	orq	$-0x10000, %r14         # imm = 0xFFFF0000
               	testq	%rbp, %rbp
               	cmovneq	%r14, %rdx
               	imulq	%rdx, %rcx
               	movq	%r9, %rdx
               	shlq	$0x8, %rdx
               	orq	%r11, %rdx
               	movq	%r10, %rbp
               	shlq	$0x8, %rbp
               	orq	%rbx, %rbp
               	imulq	%rbp, %rdx
               	shlq	$0x8, %r9
               	orq	%r11, %r9
               	shlq	$0x8, %r10
               	orq	%rbx, %r10
               	addq	%r10, %r9
               	incq	%r9
               	shrq	%r9
               	movb	%r9b, 0x40(%rsp,%rax)
               	shrq	$0x8, %r9
               	movb	%r9b, 0x41(%rsp,%rax)
               	movq	%rcx, %r9
               	sarq	$0x10, %r9
               	movb	%r9b, 0x60(%rsp,%rax)
               	shrq	$0x8, %r9
               	movb	%r9b, 0x61(%rsp,%rax)
               	shrq	$0x10, %rdx
               	movb	%dl, 0x80(%rsp,%rax)
               	shrq	$0x8, %rdx
               	movb	%dl, 0x81(%rsp,%rax)
               	movq	%rcx, %rdx
               	sarq	$0xe, %rdx
               	incq	%rdx
               	sarq	%rdx
               	movb	%dl, 0xa0(%rsp,%rax)
               	shrq	$0x8, %rdx
               	movb	%dl, 0xa1(%rsp,%rax)
               	movb	%cl, 0xc0(%rsp,%rax)
               	shrq	$0x8, %rcx
               	movb	%cl, 0xc1(%rsp,%rax)
               	incq	%r8
               	cmpl	$0x10, %r8d
               	jl	<addr>
               	movzbq	0x3(%rdi), %rax
               	shlq	$0x8, %rax
               	movzbq	0x2(%rdi), %rcx
               	orq	%rcx, %rax
               	shlq	$0x8, %rax
               	movzbq	0x1(%rdi), %rcx
               	orq	%rcx, %rax
               	shlq	$0x8, %rax
               	movzbq	(%rdi), %rcx
               	orq	%rcx, %rax
               	movq	%rax, %rcx
               	shrq	$0x1f, %rcx
               	movabsq	$-0x100000000, %rdx     # imm = 0xFFFFFFFF00000000
               	orq	%rax, %rdx
               	testq	%rcx, %rcx
               	cmovneq	%rdx, %rax
               	movzbq	0x3(%rsi), %rcx
               	shlq	$0x8, %rcx
               	movzbq	0x2(%rsi), %rdx
               	orq	%rdx, %rcx
               	shlq	$0x8, %rcx
               	movzbq	0x1(%rsi), %rdx
               	orq	%rdx, %rcx
               	shlq	$0x8, %rcx
               	movzbq	(%rsi), %rdx
               	orq	%rdx, %rcx
               	movq	%rcx, %rdx
               	shrq	$0x1f, %rdx
               	movabsq	$-0x100000000, %r8      # imm = 0xFFFFFFFF00000000
               	orq	%rcx, %r8
               	testq	%rdx, %rdx
               	cmovneq	%r8, %rcx
               	imulq	%rcx, %rax
               	movq	%rax, %rdx
               	shrq	$0x8, %rdx
               	movq	%rax, %rcx
               	andq	$-0xff01, %rcx          # imm = 0xFFFF00FF
               	shlq	$0x8, %rdx
               	orq	%rdx, %rcx
               	movq	%rax, %rdx
               	shrq	$0x10, %rdx
               	andq	$-0xff0001, %rcx        # imm = 0xFF00FFFF
               	shlq	$0x10, %rdx
               	orq	%rdx, %rcx
               	movq	%rax, %rdx
               	shrq	$0x18, %rdx
               	movabsq	$-0xff000001, %r11      # imm = 0xFFFFFFFF00FFFFFF
               	andq	%r11, %rcx
               	shlq	$0x18, %rdx
               	orq	%rdx, %rcx
               	movq	%rax, %rdx
               	shrq	$0x20, %rdx
               	movabsq	$-0xff00000001, %r11    # imm = 0xFFFFFF00FFFFFFFF
               	andq	%r11, %rcx
               	shlq	$0x20, %rdx
               	orq	%rdx, %rcx
               	movq	%rax, %rdx
               	shrq	$0x28, %rdx
               	movabsq	$-0xff0000000001, %r11  # imm = 0xFFFF00FFFFFFFFFF
               	andq	%r11, %rcx
               	shlq	$0x28, %rdx
               	orq	%rdx, %rcx
               	movq	%rax, %rdx
               	shrq	$0x30, %rdx
               	movabsq	$-0xff000000000001, %r11 # imm = 0xFF00FFFFFFFFFFFF
               	andq	%r11, %rcx
               	shlq	$0x30, %rdx
               	orq	%rdx, %rcx
               	shrq	$0x38, %rax
               	movabsq	$0xffffffffffffff, %r8  # imm = 0xFFFFFFFFFFFFFF
               	andq	%rcx, %r8
               	shlq	$0x38, %rax
               	orq	%rax, %r8
               	movzbq	0xb(%rdi), %rax
               	shlq	$0x8, %rax
               	movzbq	0xa(%rdi), %rcx
               	orq	%rcx, %rax
               	shlq	$0x8, %rax
               	movzbq	0x9(%rdi), %rcx
               	orq	%rcx, %rax
               	shlq	$0x8, %rax
               	movzbq	0x8(%rdi), %rcx
               	orq	%rcx, %rax
               	movq	%rax, %rcx
               	shrq	$0x1f, %rcx
               	movabsq	$-0x100000000, %rdx     # imm = 0xFFFFFFFF00000000
               	orq	%rax, %rdx
               	testq	%rcx, %rcx
               	cmovneq	%rdx, %rax
               	movzbq	0xb(%rsi), %rcx
               	shlq	$0x8, %rcx
               	movzbq	0xa(%rsi), %rdx
               	orq	%rdx, %rcx
               	shlq	$0x8, %rcx
               	movzbq	0x9(%rsi), %rdx
               	orq	%rdx, %rcx
               	shlq	$0x8, %rcx
               	movzbq	0x8(%rsi), %rdx
               	orq	%rdx, %rcx
               	movq	%rcx, %rdx
               	shrq	$0x1f, %rdx
               	movabsq	$-0x100000000, %r9      # imm = 0xFFFFFFFF00000000
               	orq	%rcx, %r9
               	testq	%rdx, %rdx
               	cmovneq	%r9, %rcx
               	imulq	%rcx, %rax
               	movq	%rax, %rdx
               	shrq	$0x8, %rdx
               	movq	%rax, %rcx
               	andq	$-0xff01, %rcx          # imm = 0xFFFF00FF
               	shlq	$0x8, %rdx
               	orq	%rdx, %rcx
               	movq	%rax, %rdx
               	shrq	$0x10, %rdx
               	andq	$-0xff0001, %rcx        # imm = 0xFF00FFFF
               	shlq	$0x10, %rdx
               	orq	%rdx, %rcx
               	movq	%rax, %rdx
               	shrq	$0x18, %rdx
               	movabsq	$-0xff000001, %r11      # imm = 0xFFFFFFFF00FFFFFF
               	andq	%r11, %rcx
               	shlq	$0x18, %rdx
               	orq	%rdx, %rcx
               	movq	%rax, %rdx
               	shrq	$0x20, %rdx
               	movabsq	$-0xff00000001, %r11    # imm = 0xFFFFFF00FFFFFFFF
               	andq	%r11, %rcx
               	shlq	$0x20, %rdx
               	orq	%rdx, %rcx
               	movq	%rax, %rdx
               	shrq	$0x28, %rdx
               	movabsq	$-0xff0000000001, %r11  # imm = 0xFFFF00FFFFFFFFFF
               	andq	%r11, %rcx
               	shlq	$0x28, %rdx
               	orq	%rdx, %rcx
               	movq	%rax, %rdx
               	shrq	$0x30, %rdx
               	movabsq	$-0xff000000000001, %r11 # imm = 0xFF00FFFFFFFFFFFF
               	andq	%r11, %rcx
               	shlq	$0x30, %rdx
               	orq	%rdx, %rcx
               	shrq	$0x38, %rax
               	movabsq	$0xffffffffffffff, %r9  # imm = 0xFFFFFFFFFFFFFF
               	andq	%rcx, %r9
               	shlq	$0x38, %rax
               	orq	%rax, %r9
               	movzbq	0x13(%rdi), %rax
               	shlq	$0x8, %rax
               	movzbq	0x12(%rdi), %rcx
               	orq	%rcx, %rax
               	shlq	$0x8, %rax
               	movzbq	0x11(%rdi), %rcx
               	orq	%rcx, %rax
               	shlq	$0x8, %rax
               	movzbq	0x10(%rdi), %rcx
               	orq	%rcx, %rax
               	movq	%rax, %rcx
               	shrq	$0x1f, %rcx
               	movabsq	$-0x100000000, %rdx     # imm = 0xFFFFFFFF00000000
               	orq	%rax, %rdx
               	testq	%rcx, %rcx
               	cmovneq	%rdx, %rax
               	movzbq	0x13(%rsi), %rcx
               	shlq	$0x8, %rcx
               	movzbq	0x12(%rsi), %rdx
               	orq	%rdx, %rcx
               	shlq	$0x8, %rcx
               	movzbq	0x11(%rsi), %rdx
               	orq	%rdx, %rcx
               	shlq	$0x8, %rcx
               	movzbq	0x10(%rsi), %rdx
               	orq	%rdx, %rcx
               	movq	%rcx, %rdx
               	shrq	$0x1f, %rdx
               	movabsq	$-0x100000000, %r10     # imm = 0xFFFFFFFF00000000
               	orq	%rcx, %r10
               	testq	%rdx, %rdx
               	cmovneq	%r10, %rcx
               	imulq	%rcx, %rax
               	movq	%rax, %rdx
               	shrq	$0x8, %rdx
               	movq	%rax, %rcx
               	andq	$-0xff01, %rcx          # imm = 0xFFFF00FF
               	shlq	$0x8, %rdx
               	orq	%rdx, %rcx
               	movq	%rax, %rdx
               	shrq	$0x10, %rdx
               	andq	$-0xff0001, %rcx        # imm = 0xFF00FFFF
               	shlq	$0x10, %rdx
               	orq	%rdx, %rcx
               	movq	%rax, %rdx
               	shrq	$0x18, %rdx
               	movabsq	$-0xff000001, %r11      # imm = 0xFFFFFFFF00FFFFFF
               	andq	%r11, %rcx
               	shlq	$0x18, %rdx
               	orq	%rdx, %rcx
               	movq	%rax, %rdx
               	shrq	$0x20, %rdx
               	movabsq	$-0xff00000001, %r11    # imm = 0xFFFFFF00FFFFFFFF
               	andq	%r11, %rcx
               	shlq	$0x20, %rdx
               	orq	%rdx, %rcx
               	movq	%rax, %rdx
               	shrq	$0x28, %rdx
               	movabsq	$-0xff0000000001, %r11  # imm = 0xFFFF00FFFFFFFFFF
               	andq	%r11, %rcx
               	shlq	$0x28, %rdx
               	orq	%rdx, %rcx
               	movq	%rax, %rdx
               	shrq	$0x30, %rdx
               	movabsq	$-0xff000000000001, %r11 # imm = 0xFF00FFFFFFFFFFFF
               	andq	%r11, %rcx
               	shlq	$0x30, %rdx
               	orq	%rdx, %rcx
               	shrq	$0x38, %rax
               	movabsq	$0xffffffffffffff, %r10 # imm = 0xFFFFFFFFFFFFFF
               	andq	%rcx, %r10
               	shlq	$0x38, %rax
               	orq	%rax, %r10
               	movzbq	0x1b(%rdi), %rax
               	shlq	$0x8, %rax
               	movzbq	0x1a(%rdi), %rcx
               	orq	%rcx, %rax
               	shlq	$0x8, %rax
               	movzbq	0x19(%rdi), %rcx
               	orq	%rcx, %rax
               	shlq	$0x8, %rax
               	movzbq	0x18(%rdi), %rcx
               	orq	%rcx, %rax
               	movq	%rax, %rcx
               	shrq	$0x1f, %rcx
               	movabsq	$-0x100000000, %rdx     # imm = 0xFFFFFFFF00000000
               	orq	%rax, %rdx
               	testq	%rcx, %rcx
               	cmovneq	%rdx, %rax
               	movzbq	0x1b(%rsi), %rcx
               	shlq	$0x8, %rcx
               	movzbq	0x1a(%rsi), %rdx
               	orq	%rdx, %rcx
               	shlq	$0x8, %rcx
               	movzbq	0x19(%rsi), %rdx
               	orq	%rdx, %rcx
               	shlq	$0x8, %rcx
               	movzbq	0x18(%rsi), %rdx
               	orq	%rdx, %rcx
               	movq	%rcx, %rdx
               	shrq	$0x1f, %rdx
               	movabsq	$-0x100000000, %r11     # imm = 0xFFFFFFFF00000000
               	orq	%rcx, %r11
               	testq	%rdx, %rdx
               	cmovneq	%r11, %rcx
               	imulq	%rcx, %rax
               	movq	%rax, %rdx
               	shrq	$0x8, %rdx
               	movq	%rax, %rcx
               	andq	$-0xff01, %rcx          # imm = 0xFFFF00FF
               	shlq	$0x8, %rdx
               	orq	%rdx, %rcx
               	movq	%rax, %rdx
               	shrq	$0x10, %rdx
               	andq	$-0xff0001, %rcx        # imm = 0xFF00FFFF
               	shlq	$0x10, %rdx
               	orq	%rdx, %rcx
               	movq	%rax, %rdx
               	shrq	$0x18, %rdx
               	movabsq	$-0xff000001, %r14      # imm = 0xFFFFFFFF00FFFFFF
               	andq	%r14, %rcx
               	shlq	$0x18, %rdx
               	orq	%rdx, %rcx
               	movq	%rax, %rdx
               	shrq	$0x20, %rdx
               	movabsq	$-0xff00000001, %r14    # imm = 0xFFFFFF00FFFFFFFF
               	andq	%r14, %rcx
               	shlq	$0x20, %rdx
               	orq	%rdx, %rcx
               	movq	%rax, %rdx
               	shrq	$0x28, %rdx
               	movabsq	$-0xff0000000001, %r14  # imm = 0xFFFF00FFFFFFFFFF
               	andq	%r14, %rcx
               	shlq	$0x28, %rdx
               	orq	%rdx, %rcx
               	movq	%rax, %rdx
               	shrq	$0x30, %rdx
               	movabsq	$-0xff000000000001, %r14 # imm = 0xFF00FFFFFFFFFFFF
               	andq	%r14, %rcx
               	shlq	$0x30, %rdx
               	orq	%rdx, %rcx
               	shrq	$0x38, %rax
               	movabsq	$0xffffffffffffff, %rdx # imm = 0xFFFFFFFFFFFFFF
               	andq	%rcx, %rdx
               	shlq	$0x38, %rax
               	orq	%rax, %rdx
               	vmovups	(%rdi), %ymm1
               	vmovups	(%rsi), %ymm2
               	vpavgb	%ymm2, %ymm1, %ymm0
               	vmovq	%xmm0, %rax
               	xorq	0x20(%rsp), %rax
               	vpextrq	$0x1, %xmm0, %rcx
               	xorq	0x28(%rsp), %rcx
               	orq	%rcx, %rax
               	vextracti128	$0x1, %ymm0, %xmm3
               	vmovq	%xmm3, %rcx
               	xorq	0x30(%rsp), %rcx
               	orq	%rcx, %rax
               	vextracti128	$0x1, %ymm0, %xmm0
               	vpextrq	$0x1, %xmm0, %rcx
               	xorq	0x38(%rsp), %rcx
               	orq	%rcx, %rax
               	testq	%rax, %rax
               	jne	<addr>
               	vpavgw	%ymm2, %ymm1, %ymm0
               	vmovq	%xmm0, %rax
               	xorq	0x40(%rsp), %rax
               	vpextrq	$0x1, %xmm0, %rcx
               	xorq	0x48(%rsp), %rcx
               	orq	%rcx, %rax
               	vextracti128	$0x1, %ymm0, %xmm3
               	vmovq	%xmm3, %rcx
               	xorq	0x50(%rsp), %rcx
               	orq	%rcx, %rax
               	vextracti128	$0x1, %ymm0, %xmm0
               	vpextrq	$0x1, %xmm0, %rcx
               	xorq	0x58(%rsp), %rcx
               	orq	%rcx, %rax
               	testq	%rax, %rax
               	jne	<addr>
               	vpmulhw	%ymm2, %ymm1, %ymm0
               	vmovq	%xmm0, %rax
               	xorq	0x60(%rsp), %rax
               	vpextrq	$0x1, %xmm0, %rcx
               	xorq	0x68(%rsp), %rcx
               	orq	%rcx, %rax
               	vextracti128	$0x1, %ymm0, %xmm3
               	vmovq	%xmm3, %rcx
               	xorq	0x70(%rsp), %rcx
               	orq	%rcx, %rax
               	vextracti128	$0x1, %ymm0, %xmm0
               	vpextrq	$0x1, %xmm0, %rcx
               	xorq	0x78(%rsp), %rcx
               	orq	%rcx, %rax
               	testq	%rax, %rax
               	jne	<addr>
               	vpmulhuw	%ymm2, %ymm1, %ymm0
               	vmovq	%xmm0, %rax
               	xorq	0x80(%rsp), %rax
               	vpextrq	$0x1, %xmm0, %rcx
               	xorq	0x88(%rsp), %rcx
               	orq	%rcx, %rax
               	vextracti128	$0x1, %ymm0, %xmm3
               	vmovq	%xmm3, %rcx
               	xorq	0x90(%rsp), %rcx
               	orq	%rcx, %rax
               	vextracti128	$0x1, %ymm0, %xmm0
               	vpextrq	$0x1, %xmm0, %rcx
               	xorq	0x98(%rsp), %rcx
               	orq	%rcx, %rax
               	testq	%rax, %rax
               	jne	<addr>
               	vpmulhrsw	%ymm2, %ymm1, %ymm0
               	vmovq	%xmm0, %rax
               	xorq	0xa0(%rsp), %rax
               	vpextrq	$0x1, %xmm0, %rcx
               	xorq	0xa8(%rsp), %rcx
               	orq	%rcx, %rax
               	vextracti128	$0x1, %ymm0, %xmm3
               	vmovq	%xmm3, %rcx
               	xorq	0xb0(%rsp), %rcx
               	orq	%rcx, %rax
               	vextracti128	$0x1, %ymm0, %xmm0
               	vpextrq	$0x1, %xmm0, %rcx
               	xorq	0xb8(%rsp), %rcx
               	orq	%rcx, %rax
               	testq	%rax, %rax
               	jne	<addr>
               	vpmullw	%ymm2, %ymm1, %ymm0
               	vmovq	%xmm0, %rax
               	xorq	0xc0(%rsp), %rax
               	vpextrq	$0x1, %xmm0, %rcx
               	xorq	0xc8(%rsp), %rcx
               	orq	%rcx, %rax
               	vextracti128	$0x1, %ymm0, %xmm3
               	vmovq	%xmm3, %rcx
               	xorq	0xd0(%rsp), %rcx
               	orq	%rcx, %rax
               	vextracti128	$0x1, %ymm0, %xmm0
               	vpextrq	$0x1, %xmm0, %rcx
               	xorq	0xd8(%rsp), %rcx
               	orq	%rcx, %rax
               	testq	%rax, %rax
               	jne	<addr>
               	vpmuldq	%ymm2, %ymm1, %ymm0
               	vmovq	%xmm0, %rax
               	xorq	%r8, %rax
               	vpextrq	$0x1, %xmm0, %rcx
               	xorq	%r9, %rcx
               	orq	%rcx, %rax
               	vextracti128	$0x1, %ymm0, %xmm1
               	vmovq	%xmm1, %rcx
               	xorq	%r10, %rcx
               	orq	%rcx, %rax
               	vextracti128	$0x1, %ymm0, %xmm0
               	vzeroupper
               	vpextrq	$0x1, %xmm0, %rcx
               	xorq	%rdx, %rcx
               	orq	%rcx, %rax
               	testq	%rax, %rax
               	jne	<addr>
               	xorl	%eax, %eax
               	popq	%rbx
               	popq	%rbp
               	popq	%r14
               	addq	$0xd0, %rsp
               	retq
               	vzeroupper
               	movl	$0x2, %eax
               	jmp	<addr>

<model_horizontal>:
               	subq	$0x38, %rsp
               	pushq	%r15
               	pushq	%r14
               	pushq	%r13
               	pushq	%r12
               	pushq	%rbp
               	pushq	%rbx
               	movq	%rdi, 0x58(%rsp)
               	movq	%r9, 0x38(%rsp)
               	movq	%r8, 0x40(%rsp)
               	movq	%rcx, 0x48(%rsp)
               	movq	%rdx, %r14
               	movq	%rsi, 0x50(%rsp)
               	movl	$0x8, %eax
               	cltd
               	idivl	%r14d
               	movq	%rax, %rsi
               	xorl	%r9d, %r9d
               	leal	-0x1(%r14), %ebx
               	movl	%r14d, %eax
               	shll	$0x3, %eax
               	leal	-0x1(%rax), %ecx
               	movslq	%ecx, %r12
               	movslq	%eax, %r8
               	xorl	%r13d, %r13d
               	movq	%r9, %rdi
               	shlq	$0x4, %rdi
               	movq	0x38(%rsp), %r15
               	addq	%rdi, %r15
               	movl	%esi, %eax
               	shll	%eax
               	cmpl	%eax, %r13d
               	jge	<addr>
               	cmpl	%esi, %r13d
               	movq	0x58(%rsp), %r10
               	movq	0x50(%rsp), %r11
               	movq	%r11, %rax
               	cmovlq	%r10, %rax
               	leaq	(%rax,%rdi), %rbp
               	movl	%r13d, %eax
               	cltd
               	idivl	%esi
               	shll	%edx
               	movq	%rdx, %rcx
               	xorl	%r10d, %r10d
               	movl	%r14d, %edx
               	imull	%ecx, %edx
               	movq	%rbx, %r11
               	testl	%r11d, %r11d
               	jl	<addr>
               	shlq	$0x8, %r10
               	leal	(%rdx,%r11), %eax
               	movslq	%eax, %rax
               	movzbq	(%rbp,%rax), %rax
               	orq	%rax, %r10
               	decl	%r11d
               	testl	%r11d, %r11d
               	jge	<addr>
               	shrxq	%r12, %r10, %rax
               	testb	$0x1, %al
               	je	<addr>
               	movq	$-0x1, %rax
               	shlxq	%r8, %rax, %rax
               	orq	%rax, %r10
               	leal	0x1(%rcx), %eax
               	movq	%rax, %rdx
               	xorl	%r11d, %r11d
               	imull	%r14d, %edx
               	movq	%rbx, %rax
               	testl	%eax, %eax
               	jl	<addr>
               	shlq	$0x8, %r11
               	leal	(%rdx,%rax), %ecx
               	movslq	%ecx, %rcx
               	movzbq	(%rbp,%rcx), %rcx
               	orq	%rcx, %r11
               	decl	%eax
               	testl	%eax, %eax
               	jge	<addr>
               	shrxq	%r12, %r11, %rax
               	testb	$0x1, %al
               	je	<addr>
               	movq	$-0x1, %rax
               	shlxq	%r8, %rax, %rax
               	orq	%rax, %r11
               	movq	%r10, %rax
               	subq	%r11, %rax
               	addq	%r10, %r11
               	movq	0x48(%rsp), %r10
               	testl	%r10d, %r10d
               	cmovneq	%rax, %r11
               	cmpl	$0x0, 0x40(%rsp)
               	je	<addr>
               	movl	$0x1, %eax
               	shlxq	%r12, %rax, %rax
               	negq	%rax
               	movl	$0x1, %ecx
               	shlxq	%r12, %rcx, %rcx
               	decq	%rcx
               	cmpq	%rax, %r11
               	jge	<addr>
               	movq	%rax, %r11
               	movl	%r14d, %edx
               	imull	%r13d, %edx
               	xorl	%r10d, %r10d
               	cmpl	%r14d, %r10d
               	jge	<addr>
               	leal	(%rdx,%r10), %eax
               	movslq	%eax, %rax
               	movl	%r10d, %ecx
               	shll	$0x3, %ecx
               	movslq	%ecx, %rcx
               	shrxq	%rcx, %r11, %rcx
               	movb	%cl, (%r15,%rax)
               	incl	%r10d
               	cmpl	%r14d, %r10d
               	jl	<addr>
               	jmp	<addr>
               	cmpq	%rcx, %r11
               	cmovgq	%rcx, %r11
               	jmp	<addr>
               	incl	%r13d
               	movl	%esi, %eax
               	shll	%eax
               	cmpl	%eax, %r13d
               	jl	<addr>
               	incq	%r9
               	cmpl	$0x2, %r9d
               	jl	<addr>
               	popq	%rbx
               	popq	%rbp
               	popq	%r12
               	popq	%r13
               	popq	%r14
               	popq	%r15
               	addq	$0x38, %rsp
               	retq

<main>:
               	pushq	%rbp
               	movq	%rsp, %rbp
               	subq	$0x218, %rsp            # imm = 0x218
               	pushq	%r15
               	pushq	%r14
               	pushq	%r13
               	pushq	%r12
               	pushq	%rbx
               	subq	$0x4c0, %rsp            # imm = 0x4C0
               	andq	$-0x20, %rsp
               	xorl	%r10d, %r10d
               	movq	%r10, -0x1c8(%rbp)
               	movq	-0x1c8(%rbp), %r11
               	movq	%r11, -0x168(%rbp)
               	jmp	<addr>
               	movq	%cs:-0x168(%rbp), %r10
               	orl	%eax, %r10d
               	movq	%r10, %cs:-0x168(%rbp)
               	addq	$0x1, %cs:-0x1c8(%rbp)
               	movq	-0x1c8(%rbp), %rax
               	cmpl	$0x12c, %eax            # imm = 0x12C
               	jge	<addr>
               	xorl	%edx, %edx
               	jmp	<addr>
               	movb	%al, -0x140(%rbp,%rdx)
               	incq	%rdx
               	cmpl	$0x20, %edx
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
               	movabsq	$0x2545f4914f6cdd1d, %r11 # imm = 0x2545F4914F6CDD1D
               	imulq	%r11, %rax
               	movq	%rax, %rcx
               	shrq	$0x3c, %rcx
               	cmpl	$0x4, %ecx
               	jae	<addr>
               	leaq	<rip>, %rcx # <addr>
               	shrq	$0x3a, %rax
               	andq	$0x3, %rax
               	movzbq	(%rcx,%rax), %rax
               	jmp	<addr>
               	shrq	$0x18, %rax
               	andl	$0xff, %eax
               	jmp	<addr>
               	xorl	%edx, %edx
               	jmp	<addr>
               	movb	%al, -0x120(%rbp,%rdx)
               	incq	%rdx
               	cmpl	$0x20, %edx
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
               	movabsq	$0x2545f4914f6cdd1d, %r11 # imm = 0x2545F4914F6CDD1D
               	imulq	%r11, %rax
               	movq	%rax, %rcx
               	shrq	$0x3c, %rcx
               	cmpl	$0x4, %ecx
               	jae	<addr>
               	leaq	<rip>, %rcx # <addr>
               	shrq	$0x3a, %rax
               	andq	$0x3, %rax
               	movzbq	(%rcx,%rax), %rax
               	jmp	<addr>
               	shrq	$0x18, %rax
               	andl	$0xff, %eax
               	jmp	<addr>
               	movq	-0x1c8(%rbp), %rcx
               	imulq	$0x33333334, %rcx, %rax # imm = 0x33333334
               	shrq	$0x20, %rax
               	leal	(%rax,%rax,4), %eax
               	subl	%eax, %ecx
               	testl	%ecx, %ecx
               	jne	<addr>
               	leaq	-0x120(%rbp), %rax
               	leaq	0x8(%rax), %rcx
               	leaq	-0x140(%rbp), %rax
               	addq	$0x8, %rax
               	movq	(%rax), %r10
               	movq	%r10, (%rcx)
               	vzeroupper
               	vmovups	-0x140(%rbp), %ymm2
               	vmovups	-0x120(%rbp), %ymm1
               	vpaddsb	%ymm1, %ymm2, %ymm0
               	vmovups	%ymm0, (%rsp)
               	vpaddsw	%ymm1, %ymm2, %ymm0
               	vmovups	%ymm0, 0x20(%rsp)
               	vpaddusb	%ymm1, %ymm2, %ymm0
               	vmovups	%ymm0, 0x40(%rsp)
               	vpaddusw	%ymm1, %ymm2, %ymm0
               	vmovups	%ymm0, 0x60(%rsp)
               	vpsubsb	%ymm1, %ymm2, %ymm0
               	vmovups	%ymm0, 0x80(%rsp)
               	vpsubsw	%ymm1, %ymm2, %ymm0
               	vmovups	%ymm0, 0xa0(%rsp)
               	vpsubusb	%ymm1, %ymm2, %ymm0
               	vmovups	%ymm0, 0xc0(%rsp)
               	vpsubusw	%ymm1, %ymm2, %ymm0
               	vmovups	%ymm0, 0xe0(%rsp)
               	xorl	%r10d, %r10d
               	movq	%r10, -0x148(%rbp)
               	vzeroupper
               	movq	-0x148(%rbp), %rcx
               	cmpl	$0x8, %ecx
               	jge	<addr>
               	movl	$0x2, %eax
               	movl	$0x1, %ebx
               	testb	$0x1, %cl
               	cmovneq	%rax, %rbx
               	movq	-0x148(%rbp), %r12
               	andl	$0x2, %r12d
               	leaq	-0x1(%rbx), %r8
               	xorl	%r13d, %r13d
               	movl	$0x20, %eax
               	cltd
               	idivl	%ebx
               	cmpl	%eax, %r13d
               	jge	<addr>
               	xorl	%esi, %esi
               	movq	%rbx, %rdx
               	imulq	%r13, %rdx
               	movq	%r8, %rcx
               	testl	%ecx, %ecx
               	jl	<addr>
               	shlq	$0x8, %rsi
               	leaq	(%rdx,%rcx), %rax
               	movzbq	-0x140(%rbp,%rax), %rax
               	orq	%rax, %rsi
               	decq	%rcx
               	testl	%ecx, %ecx
               	jge	<addr>
               	nop
               	testl	%r12d, %r12d
               	jne	<addr>
               	movq	%rbx, %rcx
               	shlq	$0x3, %rcx
               	leaq	-0x1(%rcx), %rax
               	shrxq	%rax, %rsi, %rax
               	testb	$0x1, %al
               	je	<addr>
               	movq	$-0x1, %rax
               	shlxq	%rcx, %rax, %rax
               	orq	%rax, %rsi
               	xorl	%ecx, %ecx
               	movq	%rbx, %rdi
               	imulq	%r13, %rdi
               	movq	%r8, %rdx
               	testl	%edx, %edx
               	jl	<addr>
               	shlq	$0x8, %rcx
               	leaq	(%rdi,%rdx), %rax
               	movzbq	-0x120(%rbp,%rax), %rax
               	orq	%rax, %rcx
               	decq	%rdx
               	testl	%edx, %edx
               	jge	<addr>
               	testl	%r12d, %r12d
               	jne	<addr>
               	movq	%rbx, %rdx
               	shlq	$0x3, %rdx
               	leaq	-0x1(%rdx), %rax
               	shrxq	%rax, %rcx, %rax
               	testb	$0x1, %al
               	je	<addr>
               	movq	$-0x1, %rax
               	shlxq	%rdx, %rax, %rax
               	orq	%rax, %rcx
               	movq	%rsi, %rdx
               	subq	%rcx, %rdx
               	addq	%rsi, %rcx
               	movq	-0x148(%rbp), %rax
               	cmpl	$0x4, %eax
               	cmovlq	%rcx, %rdx
               	testl	%r12d, %r12d
               	jne	<addr>
               	movl	$0x1, %ecx
               	movq	%rbx, %rax
               	shlq	$0x3, %rax
               	decq	%rax
               	shlxq	%rax, %rcx, %rax
               	movq	%rax, %rsi
               	negq	%rsi
               	decq	%rax
               	cmpq	%rsi, %rdx
               	jge	<addr>
               	movl	%ebx, %edi
               	imull	%r13d, %edi
               	xorl	%ecx, %ecx
               	cmpl	%ebx, %ecx
               	jge	<addr>
               	leal	(%rdi,%rcx), %eax
               	movslq	%eax, %rdx
               	movl	%ecx, %eax
               	shll	$0x3, %eax
               	movslq	%eax, %rax
               	shrxq	%rax, %rsi, %rax
               	movb	%al, -0x100(%rbp,%rdx)
               	incl	%ecx
               	cmpl	%ebx, %ecx
               	jl	<addr>
               	jmp	<addr>
               	cmpq	%rax, %rdx
               	movq	%rdx, %rsi
               	cmovgq	%rax, %rsi
               	jmp	<addr>
               	xorl	%esi, %esi
               	movl	$0x1, %ecx
               	movq	%rbx, %rax
               	shlq	$0x3, %rax
               	shlxq	%rax, %rcx, %rax
               	decq	%rax
               	jmp	<addr>
               	incq	%r13
               	movl	$0x20, %eax
               	cltd
               	idivl	%ebx
               	cmpl	%eax, %r13d
               	jl	<addr>
               	leaq	(%rsp), %rcx
               	movq	-0x148(%rbp), %rax
               	shlq	$0x5, %rax
               	addq	%rcx, %rax
               	vmovups	(%rax), %ymm1
               	vmovq	%xmm1, %rdx
               	xorq	-0x100(%rbp), %rdx
               	vpextrq	$0x1, %xmm1, %rax
               	xorq	-0xf8(%rbp), %rax
               	orq	%rax, %rdx
               	vextracti128	$0x1, %ymm1, %xmm0
               	vmovq	%xmm0, %rax
               	xorq	-0xf0(%rbp), %rax
               	orq	%rax, %rdx
               	vextracti128	$0x1, %ymm1, %xmm0
               	vzeroupper
               	vpextrq	$0x1, %xmm0, %rax
               	xorq	-0xe8(%rbp), %rax
               	orq	%rax, %rdx
               	testq	%rdx, %rdx
               	jne	<addr>
               	addq	$0x1, -0x148(%rbp)
               	movq	-0x148(%rbp), %rcx
               	cmpl	$0x8, %ecx
               	jl	<addr>
               	xorl	%eax, %eax
               	movq	-0x168(%rbp), %rbx
               	orl	%eax, %ebx
               	leaq	-0x140(%rbp), %rdi
               	leaq	-0x120(%rbp), %rsi
               	callq	<addr>
               	movl	%ebx, %r10d
               	orl	%eax, %r10d
               	movq	%r10, -0x150(%rbp)
               	vmovups	-0x140(%rbp), %ymm1
               	vmovups	-0x120(%rbp), %ymm0
               	vpminsb	%ymm0, %ymm1, %ymm2
               	vmovups	%ymm2, 0x1c0(%rsp)
               	vpmaxsb	%ymm0, %ymm1, %ymm2
               	vmovups	%ymm2, 0x1e0(%rsp)
               	vpminsw	%ymm0, %ymm1, %ymm2
               	vmovups	%ymm2, 0x200(%rsp)
               	vpmaxsw	%ymm0, %ymm1, %ymm2
               	vmovups	%ymm2, 0x220(%rsp)
               	vpminsd	%ymm0, %ymm1, %ymm2
               	vmovups	%ymm2, 0x240(%rsp)
               	vpmaxsd	%ymm0, %ymm1, %ymm2
               	vmovups	%ymm2, 0x260(%rsp)
               	vpminub	%ymm0, %ymm1, %ymm2
               	vmovups	%ymm2, 0x280(%rsp)
               	vpmaxub	%ymm0, %ymm1, %ymm2
               	vmovups	%ymm2, 0x2a0(%rsp)
               	vpminuw	%ymm0, %ymm1, %ymm2
               	vmovups	%ymm2, 0x2c0(%rsp)
               	vpmaxuw	%ymm0, %ymm1, %ymm2
               	vmovups	%ymm2, 0x2e0(%rsp)
               	vpminud	%ymm0, %ymm1, %ymm2
               	vmovups	%ymm2, 0x300(%rsp)
               	vpmaxud	%ymm0, %ymm1, %ymm0
               	vmovups	%ymm0, 0x320(%rsp)
               	xorl	%r10d, %r10d
               	movq	%r10, -0x148(%rbp)
               	vzeroupper
               	movq	-0x148(%rbp), %rdx
               	cmpl	$0xc, %edx
               	jge	<addr>
               	movl	$0x1, %esi
               	movq	%rdx, %rcx
               	shrq	%rcx
               	imulq	$0x55555556, %rcx, %rax # imm = 0x55555556
               	shrq	$0x20, %rax
               	leaq	(%rax,%rax,2), %rax
               	subq	%rax, %rcx
               	shlxq	%rcx, %rsi, %rax
               	movq	%rax, %rbx
               	cmpl	$0x6, %edx
               	setl	%r12b
               	movzbq	%r12b, %r12
               	leal	-0x1(%rbx), %r8d
               	xorl	%r13d, %r13d
               	movl	$0x20, %eax
               	cltd
               	idivl	%ebx
               	cmpl	%eax, %r13d
               	jge	<addr>
               	xorl	%esi, %esi
               	movl	%ebx, %edx
               	imull	%r13d, %edx
               	movq	%r8, %rcx
               	testl	%ecx, %ecx
               	jl	<addr>
               	shlq	$0x8, %rsi
               	leal	(%rdx,%rcx), %eax
               	movslq	%eax, %rax
               	movzbq	-0x140(%rbp,%rax), %rax
               	orq	%rax, %rsi
               	decl	%ecx
               	testl	%ecx, %ecx
               	jge	<addr>
               	testq	%r12, %r12
               	je	<addr>
               	cmpl	$0x8, %ebx
               	jge	<addr>
               	movl	%ebx, %ecx
               	shll	$0x3, %ecx
               	leal	-0x1(%rcx), %eax
               	movslq	%eax, %rax
               	shrxq	%rax, %rsi, %rax
               	testb	$0x1, %al
               	je	<addr>
               	movq	$-0x1, %rdx
               	movslq	%ecx, %rax
               	shlxq	%rax, %rdx, %rax
               	orq	%rax, %rsi
               	xorl	%ecx, %ecx
               	movl	%ebx, %edi
               	imull	%r13d, %edi
               	movq	%r8, %rdx
               	testl	%edx, %edx
               	jl	<addr>
               	shlq	$0x8, %rcx
               	leal	(%rdi,%rdx), %eax
               	movslq	%eax, %rax
               	movzbq	-0x120(%rbp,%rax), %rax
               	orq	%rax, %rcx
               	decl	%edx
               	testl	%edx, %edx
               	jge	<addr>
               	testq	%r12, %r12
               	je	<addr>
               	cmpl	$0x8, %ebx
               	jge	<addr>
               	movl	%ebx, %edx
               	shll	$0x3, %edx
               	leal	-0x1(%rdx), %eax
               	movslq	%eax, %rax
               	shrxq	%rax, %rcx, %rax
               	testb	$0x1, %al
               	je	<addr>
               	movq	$-0x1, %rdi
               	movslq	%edx, %rax
               	shlxq	%rax, %rdi, %rax
               	orq	%rax, %rcx
               	cmpq	%rcx, %rsi
               	setl	%dl
               	movzbq	%dl, %rdx
               	cmpq	%rcx, %rsi
               	setb	%al
               	movzbq	%al, %rax
               	testq	%r12, %r12
               	movq	%rax, %rdi
               	cmovneq	%rdx, %rdi
               	testl	%edi, %edi
               	sete	%dl
               	movzbq	%dl, %rdx
               	movq	-0x148(%rbp), %rax
               	testb	$0x1, %al
               	cmoveq	%rdi, %rdx
               	testq	%rdx, %rdx
               	movq	%rcx, %rdi
               	cmovneq	%rsi, %rdi
               	movl	%ebx, %esi
               	imull	%r13d, %esi
               	xorl	%ecx, %ecx
               	cmpl	%ebx, %ecx
               	jge	<addr>
               	leal	(%rsi,%rcx), %eax
               	movslq	%eax, %rdx
               	movl	%ecx, %eax
               	shll	$0x3, %eax
               	movslq	%eax, %rax
               	shrxq	%rax, %rdi, %rax
               	movb	%al, -0xa0(%rbp,%rdx)
               	incl	%ecx
               	cmpl	%ebx, %ecx
               	jl	<addr>
               	incl	%r13d
               	movl	$0x20, %eax
               	cltd
               	idivl	%ebx
               	cmpl	%eax, %r13d
               	jl	<addr>
               	leaq	%cs:0x1c0(%rsp), %rcx
               	movq	-0x148(%rbp), %rax
               	shlq	$0x5, %rax
               	addq	%rcx, %rax
               	vmovups	(%rax), %ymm1
               	vmovq	%xmm1, %rcx
               	xorq	-0xa0(%rbp), %rcx
               	vpextrq	$0x1, %xmm1, %rax
               	xorq	-0x98(%rbp), %rax
               	orq	%rax, %rcx
               	vextracti128	$0x1, %ymm1, %xmm0
               	vmovq	%xmm0, %rax
               	xorq	-0x90(%rbp), %rax
               	orq	%rax, %rcx
               	vextracti128	$0x1, %ymm1, %xmm0
               	vzeroupper
               	vpextrq	$0x1, %xmm0, %rax
               	xorq	-0x88(%rbp), %rax
               	orq	%rax, %rcx
               	testq	%rcx, %rcx
               	jne	<addr>
               	addq	$0x1, %cs:-0x148(%rbp)
               	movq	%cs:-0x148(%rbp), %rdx
               	cmpl	$0xc, %edx
               	jl	<addr>
               	xorl	%r10d, %r10d
               	movq	%r10, -0x148(%rbp)
               	movq	-0x150(%rbp), %r10
               	orl	-0x148(%rbp), %r10d
               	movq	%r10, -0x148(%rbp)
               	vmovups	-0x140(%rbp), %ymm1
               	vmovups	-0x120(%rbp), %ymm2
               	vpabsb	%ymm1, %ymm0
               	vmovups	%ymm0, 0x100(%rsp)
               	vpabsw	%ymm1, %ymm0
               	vmovups	%ymm0, 0x120(%rsp)
               	vpabsd	%ymm1, %ymm0
               	vmovups	%ymm0, 0x140(%rsp)
               	vpsignb	%ymm2, %ymm1, %ymm0
               	vmovups	%ymm0, 0x160(%rsp)
               	vpsignw	%ymm2, %ymm1, %ymm0
               	vmovups	%ymm0, 0x180(%rsp)
               	vpsignd	%ymm2, %ymm1, %ymm0
               	vmovups	%ymm0, 0x1a0(%rsp)
               	xorl	%r12d, %r12d
               	vzeroupper
               	movl	$0x1, %eax
               	shlxq	%r12, %rax, %rax
               	movq	%rax, %r8
               	leal	-0x1(%r8), %ebx
               	xorl	%r14d, %r14d
               	movl	$0x20, %eax
               	cltd
               	idivl	%r8d
               	cmpl	%eax, %r14d
               	jge	<addr>
               	xorl	%esi, %esi
               	movl	%r8d, %edx
               	imull	%r14d, %edx
               	movq	%rbx, %rcx
               	testl	%ecx, %ecx
               	jl	<addr>
               	shlq	$0x8, %rsi
               	leal	(%rdx,%rcx), %eax
               	movslq	%eax, %rax
               	movzbq	-0x140(%rbp,%rax), %rax
               	orq	%rax, %rsi
               	decl	%ecx
               	testl	%ecx, %ecx
               	jge	<addr>
               	cmpl	$0x8, %r8d
               	jge	<addr>
               	movl	%r8d, %ecx
               	shll	$0x3, %ecx
               	leal	-0x1(%rcx), %eax
               	movslq	%eax, %rax
               	shrxq	%rax, %rsi, %rax
               	testb	$0x1, %al
               	je	<addr>
               	movq	$-0x1, %rdx
               	movslq	%ecx, %rax
               	shlxq	%rax, %rdx, %rax
               	orq	%rax, %rsi
               	xorl	%edx, %edx
               	movl	%r8d, %edi
               	imull	%r14d, %edi
               	movq	%rbx, %rcx
               	testl	%ecx, %ecx
               	jl	<addr>
               	shlq	$0x8, %rdx
               	leal	(%rdi,%rcx), %eax
               	movslq	%eax, %rax
               	movzbq	-0x120(%rbp,%rax), %rax
               	orq	%rax, %rdx
               	decl	%ecx
               	testl	%ecx, %ecx
               	jge	<addr>
               	cmpl	$0x8, %r8d
               	jge	<addr>
               	movl	%r8d, %ecx
               	shll	$0x3, %ecx
               	leal	-0x1(%rcx), %eax
               	movslq	%eax, %rax
               	shrxq	%rax, %rdx, %rax
               	testb	$0x1, %al
               	je	<addr>
               	movq	$-0x1, %rdi
               	movslq	%ecx, %rax
               	shlxq	%rax, %rdi, %rax
               	orq	%rax, %rdx
               	movq	%rsi, %rcx
               	negq	%rcx
               	testq	%rsi, %rsi
               	movq	%rsi, %r10
               	cmovlq	%rcx, %r10
               	movl	%r8d, %r9d
               	imull	%r14d, %r9d
               	xorl	%ecx, %ecx
               	cmpl	%r8d, %ecx
               	jge	<addr>
               	leal	(%r9,%rcx), %eax
               	movslq	%eax, %rdi
               	movl	%ecx, %eax
               	shll	$0x3, %eax
               	movslq	%eax, %rax
               	shrxq	%rax, %r10, %rax
               	movb	%al, -0xe0(%rbp,%rdi)
               	incl	%ecx
               	cmpl	%r8d, %ecx
               	jl	<addr>
               	testq	%rdx, %rdx
               	jge	<addr>
               	negq	%rsi
               	movl	%r8d, %edi
               	imull	%r14d, %edi
               	xorl	%ecx, %ecx
               	cmpl	%r8d, %ecx
               	jge	<addr>
               	leal	(%rdi,%rcx), %eax
               	movslq	%eax, %rdx
               	movl	%ecx, %eax
               	shll	$0x3, %eax
               	movslq	%eax, %rax
               	shrxq	%rax, %rsi, %rax
               	movb	%al, -0xc0(%rbp,%rdx)
               	incl	%ecx
               	cmpl	%r8d, %ecx
               	jl	<addr>
               	jmp	<addr>
               	xorl	%eax, %eax
               	testq	%rdx, %rdx
               	cmoveq	%rax, %rsi
               	jmp	<addr>
               	incl	%r14d
               	movl	$0x20, %eax
               	cltd
               	idivl	%r8d
               	cmpl	%eax, %r14d
               	jl	<addr>
               	leaq	0x100(%rsp), %rax
               	movq	%r12, %rsi
               	shlq	$0x5, %rsi
               	addq	%rsi, %rax
               	vmovups	(%rax), %ymm1
               	vmovq	%xmm1, %rdx
               	xorq	-0xe0(%rbp), %rdx
               	vpextrq	$0x1, %xmm1, %rax
               	xorq	-0xd8(%rbp), %rax
               	orq	%rax, %rdx
               	vextracti128	$0x1, %ymm1, %xmm0
               	vmovq	%xmm0, %rax
               	xorq	-0xd0(%rbp), %rax
               	orq	%rax, %rdx
               	vextracti128	$0x1, %ymm1, %xmm0
               	vzeroupper
               	vpextrq	$0x1, %xmm0, %rax
               	xorq	-0xc8(%rbp), %rax
               	orq	%rax, %rdx
               	testq	%rdx, %rdx
               	jne	<addr>
               	leaq	0x160(%rsp), %rax
               	addq	%rsi, %rax
               	vmovups	(%rax), %ymm1
               	vmovq	%xmm1, %rdx
               	xorq	-0xc0(%rbp), %rdx
               	vpextrq	$0x1, %xmm1, %rax
               	xorq	-0xb8(%rbp), %rax
               	orq	%rax, %rdx
               	vextracti128	$0x1, %ymm1, %xmm0
               	vmovq	%xmm0, %rax
               	xorq	-0xb0(%rbp), %rax
               	orq	%rax, %rdx
               	vextracti128	$0x1, %ymm1, %xmm0
               	vzeroupper
               	vpextrq	$0x1, %xmm0, %rax
               	xorq	-0xa8(%rbp), %rax
               	orq	%rax, %rdx
               	testq	%rdx, %rdx
               	jne	<addr>
               	incq	%r12
               	nopl	(%rax,%rax)
               	cmpl	$0x3, %r12d
               	jl	<addr>
               	xorl	%eax, %eax
               	movq	-0x148(%rbp), %rbx
               	orl	%eax, %ebx
               	vmovups	-0x140(%rbp), %ymm1
               	vmovups	-0x120(%rbp), %ymm0
               	vphaddw	%ymm0, %ymm1, %ymm2
               	vphaddd	%ymm0, %ymm1, %ymm3
               	vphsubw	%ymm0, %ymm1, %ymm14
               	vmovups	%ymm14, -0x160(%rbp)
               	vphsubd	%ymm0, %ymm1, %ymm14
               	vmovups	%ymm14, -0x180(%rbp)
               	vphaddsw	%ymm0, %ymm1, %ymm14
               	vmovups	%ymm14, -0x1a0(%rbp)
               	vphsubsw	%ymm0, %ymm1, %ymm14
               	vmovups	%ymm14, -0x1c0(%rbp)
               	vmovups	%ymm2, -0x1e8(%rbp)
               	vmovups	%ymm3, -0x208(%rbp)
               	leaq	-0x140(%rbp), %rdi
               	leaq	-0x120(%rbp), %rsi
               	movl	$0x2, %edx
               	xorl	%ecx, %ecx
               	xorl	%r8d, %r8d
               	leaq	-0x80(%rbp), %r9
               	vzeroupper
               	callq	<addr>
               	vmovups	-0x1e8(%rbp), %ymm2
               	vmovups	-0x208(%rbp), %ymm3
               	vmovq	%xmm2, %rcx
               	xorq	-0x80(%rbp), %rcx
               	vpextrq	$0x1, %xmm2, %rax
               	xorq	-0x78(%rbp), %rax
               	orq	%rax, %rcx
               	vextracti128	$0x1, %ymm2, %xmm0
               	vmovq	%xmm0, %rax
               	xorq	-0x70(%rbp), %rax
               	orq	%rax, %rcx
               	vextracti128	$0x1, %ymm2, %xmm0
               	vpextrq	$0x1, %xmm0, %rax
               	xorq	-0x68(%rbp), %rax
               	orq	%rax, %rcx
               	testq	%rcx, %rcx
               	je	<addr>
               	vzeroupper
               	movl	$0x10, %eax
               	movl	%ebx, %r10d
               	orl	%eax, %r10d
               	movq	%r10, -0x148(%rbp)
               	vmovups	-0x140(%rbp), %ymm2
               	vmovups	-0x120(%rbp), %ymm1
               	vpcmpgtb	%ymm1, %ymm2, %ymm0
               	vmovups	%ymm0, 0x340(%rsp)
               	vpcmpgtw	%ymm1, %ymm2, %ymm0
               	vmovups	%ymm0, 0x360(%rsp)
               	vpcmpgtd	%ymm1, %ymm2, %ymm0
               	vmovups	%ymm0, 0x380(%rsp)
               	vpcmpgtq	%ymm1, %ymm2, %ymm0
               	vmovups	%ymm0, 0x3a0(%rsp)
               	xorl	%r12d, %r12d
               	vzeroupper
               	movl	$0x1, %eax
               	shlxq	%r12, %rax, %rax
               	movq	%rax, %r9
               	leal	-0x1(%r9), %r8d
               	xorl	%r13d, %r13d
               	movl	$0x20, %eax
               	cltd
               	idivl	%r9d
               	cmpl	%eax, %r13d
               	jge	<addr>
               	xorl	%esi, %esi
               	movl	%r9d, %edx
               	imull	%r13d, %edx
               	movq	%r8, %rcx
               	testl	%ecx, %ecx
               	jl	<addr>
               	shlq	$0x8, %rsi
               	leal	(%rdx,%rcx), %eax
               	movslq	%eax, %rax
               	movzbq	-0x140(%rbp,%rax), %rax
               	orq	%rax, %rsi
               	decl	%ecx
               	testl	%ecx, %ecx
               	jge	<addr>
               	cmpl	$0x8, %r9d
               	jge	<addr>
               	movl	%r9d, %ecx
               	shll	$0x3, %ecx
               	leal	-0x1(%rcx), %eax
               	movslq	%eax, %rax
               	shrxq	%rax, %rsi, %rax
               	testb	$0x1, %al
               	je	<addr>
               	movq	$-0x1, %rdx
               	movslq	%ecx, %rax
               	shlxq	%rax, %rdx, %rax
               	orq	%rax, %rsi
               	xorl	%ecx, %ecx
               	movl	%r9d, %edi
               	imull	%r13d, %edi
               	movq	%r8, %rdx
               	testl	%edx, %edx
               	jl	<addr>
               	shlq	$0x8, %rcx
               	leal	(%rdi,%rdx), %eax
               	movslq	%eax, %rax
               	movzbq	-0x120(%rbp,%rax), %rax
               	orq	%rax, %rcx
               	decl	%edx
               	testl	%edx, %edx
               	jge	<addr>
               	cmpl	$0x8, %r9d
               	jge	<addr>
               	movl	%r9d, %edx
               	shll	$0x3, %edx
               	leal	-0x1(%rdx), %eax
               	movslq	%eax, %rax
               	shrxq	%rax, %rcx, %rax
               	testb	$0x1, %al
               	je	<addr>
               	movq	$-0x1, %rdi
               	movslq	%edx, %rax
               	shlxq	%rax, %rdi, %rax
               	orq	%rax, %rcx
               	movq	$-0x1, %rdi
               	xorl	%edx, %edx
               	cmpq	%rcx, %rsi
               	cmovleq	%rdx, %rdi
               	movl	%r9d, %esi
               	imull	%r13d, %esi
               	xorl	%ecx, %ecx
               	cmpl	%r9d, %ecx
               	jge	<addr>
               	leal	(%rsi,%rcx), %eax
               	movslq	%eax, %rdx
               	movl	%ecx, %eax
               	shll	$0x3, %eax
               	movslq	%eax, %rax
               	shrxq	%rax, %rdi, %rax
               	movb	%al, -0x60(%rbp,%rdx)
               	incl	%ecx
               	cmpl	%r9d, %ecx
               	jl	<addr>
               	incl	%r13d
               	movl	$0x20, %eax
               	cltd
               	idivl	%r9d
               	cmpl	%eax, %r13d
               	jl	<addr>
               	leaq	%cs:0x340(%rsp), %rcx
               	movq	%r12, %rax
               	shlq	$0x5, %rax
               	addq	%rcx, %rax
               	vmovups	(%rax), %ymm1
               	vmovq	%xmm1, %rcx
               	xorq	-0x60(%rbp), %rcx
               	vpextrq	$0x1, %xmm1, %rax
               	xorq	-0x58(%rbp), %rax
               	orq	%rax, %rcx
               	vextracti128	$0x1, %ymm1, %xmm0
               	vmovq	%xmm0, %rax
               	xorq	-0x50(%rbp), %rax
               	orq	%rax, %rcx
               	vextracti128	$0x1, %ymm1, %xmm0
               	vzeroupper
               	vpextrq	$0x1, %xmm0, %rax
               	xorq	-0x48(%rbp), %rax
               	orq	%rax, %rcx
               	testq	%rcx, %rcx
               	jne	<addr>
               	incq	%r12
               	cmpl	$0x4, %r12d
               	jl	<addr>
               	xorl	%r10d, %r10d
               	movq	%r10, -0x180(%rbp)
               	movq	-0x148(%rbp), %r10
               	orl	-0x180(%rbp), %r10d
               	movq	%r10, -0x180(%rbp)
               	leaq	-0x140(%rbp), %r10
               	movq	%r10, -0x160(%rbp)
               	leaq	-0x120(%rbp), %r10
               	movq	%r10, -0x168(%rbp)
               	vmovups	-0x140(%rbp), %ymm2
               	vmovups	-0x120(%rbp), %ymm1
               	vpacksswb	%ymm1, %ymm2, %ymm0
               	vmovups	%ymm0, 0x3c0(%rsp)
               	vpackssdw	%ymm1, %ymm2, %ymm0
               	vmovups	%ymm0, 0x3e0(%rsp)
               	vpackuswb	%ymm1, %ymm2, %ymm0
               	vmovups	%ymm0, 0x400(%rsp)
               	vpackusdw	%ymm1, %ymm2, %ymm0
               	vmovups	%ymm0, 0x420(%rsp)
               	xorl	%r10d, %r10d
               	movq	%r10, -0x178(%rbp)
               	vzeroupper
               	movq	-0x178(%rbp), %rcx
               	cmpl	$0x4, %ecx
               	jge	<addr>
               	movl	$0x4, %edx
               	movl	$0x2, %eax
               	testb	$0x1, %cl
               	movq	%rax, %r10
               	cmovneq	%rdx, %r10
               	movq	%r10, -0x150(%rbp)
               	movq	-0x178(%rbp), %r10
               	cmpl	$0x2, %r10d
               	setl	%r10b
               	movzbq	%r10b, %r10
               	movq	%r10, -0x158(%rbp)
               	movl	$0x10, %eax
               	movq	-0x150(%rbp), %r9
               	cltd
               	idivl	%r9d
               	movq	%rax, %r13
               	leal	-0x1(%r9), %r14d
               	movq	%r9, %rax
               	shlq	$0x3, %rax
               	shrq	%r9
               	movq	%r9, %r12
               	shlq	$0x3, %r12
               	xorl	%r10d, %r10d
               	movq	%r10, -0x170(%rbp)
               	movq	%r10, %rcx
               	cmpl	$0x2, %ecx
               	jge	<addr>
               	shlq	$0x4, %rcx
               	leaq	-0x40(%rbp), %rdx
               	leaq	(%rdx,%rcx), %rbx
               	movq	%rcx, -0x148(%rbp)
               	xorl	%r15d, %r15d
               	movl	%r13d, %ecx
               	shll	%ecx
               	cmpl	%ecx, %r15d
               	jge	<addr>
               	cmpl	%r13d, %r15d
               	movq	-0x160(%rbp), %r10
               	movq	-0x168(%rbp), %r11
               	movq	%r11, %rcx
               	cmovlq	%r10, %rcx
               	movq	%rcx, %r8
               	addq	-0x148(%rbp), %r8
               	pushq	%rax
               	movl	%r15d, %eax
               	cltd
               	idivl	%r13d
               	popq	%rax
               	movq	%rdx, %rdi
               	xorl	%edx, %edx
               	movq	%rdi, %r10
               	movq	-0x150(%rbp), %rdi
               	imull	%r10d, %edi
               	movq	%r14, %rsi
               	testl	%esi, %esi
               	jl	<addr>
               	shlq	$0x8, %rdx
               	leal	(%rdi,%rsi), %ecx
               	movslq	%ecx, %rcx
               	movzbq	(%r8,%rcx), %rcx
               	orq	%rcx, %rdx
               	decl	%esi
               	testl	%esi, %esi
               	jge	<addr>
               	leaq	-0x1(%rax), %rcx
               	shrxq	%rcx, %rdx, %rcx
               	testb	$0x1, %cl
               	je	<addr>
               	movq	$-0x1, %rcx
               	shlxq	%rax, %rcx, %rcx
               	orq	%rcx, %rdx
               	cmpq	$0x0, -0x158(%rbp)
               	je	<addr>
               	movl	$0x1, %esi
               	leaq	-0x1(%r12), %rcx
               	shlxq	%rcx, %rsi, %rcx
               	movq	%rcx, %rdi
               	negq	%rdi
               	leaq	-0x1(%r12), %rcx
               	shlxq	%rcx, %rsi, %rcx
               	leaq	-0x1(%rcx), %rsi
               	cmpq	%rdi, %rdx
               	jge	<addr>
               	movl	%r9d, %r8d
               	imull	%r15d, %r8d
               	xorl	%edx, %edx
               	cmpl	%r9d, %edx
               	jge	<addr>
               	leal	(%r8,%rdx), %ecx
               	movslq	%ecx, %rsi
               	movl	%edx, %ecx
               	shll	$0x3, %ecx
               	movslq	%ecx, %rcx
               	shrxq	%rcx, %rdi, %rcx
               	movb	%cl, (%rbx,%rsi)
               	incl	%edx
               	cmpl	%r9d, %edx
               	jl	<addr>
               	jmp	<addr>
               	cmpq	%rsi, %rdx
               	movq	%rdx, %rdi
               	cmovgq	%rsi, %rdi
               	jmp	<addr>
               	movl	$0x1, %ecx
               	shlxq	%r12, %rcx, %rcx
               	leaq	-0x1(%rcx), %rsi
               	xorl	%edi, %edi
               	jmp	<addr>
               	incl	%r15d
               	movl	%r13d, %ecx
               	shll	%ecx
               	cmpl	%ecx, %r15d
               	jl	<addr>
               	addq	$0x1, -0x170(%rbp)
               	movq	-0x170(%rbp), %rcx
               	cmpl	$0x2, %ecx
               	jl	<addr>
               	leaq	0x3c0(%rsp), %rcx
               	movq	-0x178(%rbp), %rax
               	shlq	$0x5, %rax
               	addq	%rcx, %rax
               	vmovups	(%rax), %ymm1
               	vmovq	%xmm1, %rcx
               	xorq	-0x40(%rbp), %rcx
               	vpextrq	$0x1, %xmm1, %rax
               	xorq	-0x38(%rbp), %rax
               	orq	%rax, %rcx
               	vextracti128	$0x1, %ymm1, %xmm0
               	vmovq	%xmm0, %rax
               	xorq	-0x30(%rbp), %rax
               	orq	%rax, %rcx
               	vextracti128	$0x1, %ymm1, %xmm0
               	vzeroupper
               	vpextrq	$0x1, %xmm0, %rax
               	xorq	-0x28(%rbp), %rax
               	orq	%rax, %rcx
               	testq	%rcx, %rcx
               	jne	<addr>
               	addq	$0x1, -0x178(%rbp)
               	movq	-0x178(%rbp), %rcx
               	cmpl	$0x4, %ecx
               	jl	<addr>
               	xorl	%r10d, %r10d
               	movq	%r10, -0x168(%rbp)
               	movq	-0x180(%rbp), %r10
               	orl	-0x168(%rbp), %r10d
               	movq	%r10, -0x168(%rbp)
               	leaq	-0x140(%rbp), %r10
               	movq	%r10, -0x150(%rbp)
               	leaq	-0x120(%rbp), %r10
               	movq	%r10, -0x158(%rbp)
               	vmovups	-0x140(%rbp), %ymm2
               	vmovups	-0x120(%rbp), %ymm1
               	vpunpcklbw	%ymm1, %ymm2, %ymm0 # ymm0 = ymm2[0],ymm1[0],ymm2[1],ymm1[1],ymm2[2],ymm1[2],ymm2[3],ymm1[3],ymm2[4],ymm1[4],ymm2[5],ymm1[5],ymm2[6],ymm1[6],ymm2[7],ymm1[7],ymm2[16],ymm1[16],ymm2[17],ymm1[17],ymm2[18],ymm1[18],ymm2[19],ymm1[19],ymm2[20],ymm1[20],ymm2[21],ymm1[21],ymm2[22],ymm1[22],ymm2[23],ymm1[23]
               	vmovups	%ymm0, 0x440(%rsp)
               	vpunpcklwd	%ymm1, %ymm2, %ymm0 # ymm0 = ymm2[0],ymm1[0],ymm2[1],ymm1[1],ymm2[2],ymm1[2],ymm2[3],ymm1[3],ymm2[8],ymm1[8],ymm2[9],ymm1[9],ymm2[10],ymm1[10],ymm2[11],ymm1[11]
               	vmovups	%ymm0, 0x460(%rsp)
               	vpunpckhbw	%ymm1, %ymm2, %ymm0 # ymm0 = ymm2[8],ymm1[8],ymm2[9],ymm1[9],ymm2[10],ymm1[10],ymm2[11],ymm1[11],ymm2[12],ymm1[12],ymm2[13],ymm1[13],ymm2[14],ymm1[14],ymm2[15],ymm1[15],ymm2[24],ymm1[24],ymm2[25],ymm1[25],ymm2[26],ymm1[26],ymm2[27],ymm1[27],ymm2[28],ymm1[28],ymm2[29],ymm1[29],ymm2[30],ymm1[30],ymm2[31],ymm1[31]
               	vmovups	%ymm0, 0x480(%rsp)
               	vpunpckhwd	%ymm1, %ymm2, %ymm0 # ymm0 = ymm2[4],ymm1[4],ymm2[5],ymm1[5],ymm2[6],ymm1[6],ymm2[7],ymm1[7],ymm2[12],ymm1[12],ymm2[13],ymm1[13],ymm2[14],ymm1[14],ymm2[15],ymm1[15]
               	vmovups	%ymm0, 0x4a0(%rsp)
               	xorl	%r10d, %r10d
               	movq	%r10, -0x160(%rbp)
               	vzeroupper
               	movq	-0x160(%rbp), %rcx
               	cmpl	$0x4, %ecx
               	jge	<addr>
               	movl	$0x2, %eax
               	movl	$0x1, %r8d
               	testb	$0x1, %cl
               	cmovneq	%rax, %r8
               	movl	$0x10, %eax
               	cltd
               	idivl	%r8d
               	movq	%rax, %r12
               	movq	%r12, %rsi
               	shrq	%rsi
               	xorl	%edx, %edx
               	movq	-0x160(%rbp), %rcx
               	cmpl	$0x2, %ecx
               	movq	%rdx, %r13
               	cmovgeq	%rsi, %r13
               	leal	-0x1(%r8), %r9d
               	shrq	%r12
               	xorl	%r10d, %r10d
               	movq	%r10, -0x148(%rbp)
               	movq	%r10, %rcx
               	cmpl	$0x2, %ecx
               	jge	<addr>
               	shlq	$0x4, %rcx
               	leaq	-0x20(%rbp), %rdx
               	leaq	(%rdx,%rcx), %r14
               	movq	-0x150(%rbp), %rbx
               	addq	%rcx, %rbx
               	leaq	-0x20(%rbp), %rdx
               	leaq	(%rdx,%rcx), %rax
               	movq	-0x158(%rbp), %r11
               	addq	%rcx, %r11
               	xorl	%r15d, %r15d
               	cmpl	%r12d, %r15d
               	jge	<addr>
               	movl	%r15d, %r10d
               	shll	%r10d
               	leal	(%r13,%r15), %edi
               	xorl	%esi, %esi
               	imull	%r8d, %edi
               	movq	%r9, %rdx
               	testl	%edx, %edx
               	jl	<addr>
               	shlq	$0x8, %rsi
               	leal	(%rdi,%rdx), %ecx
               	movslq	%ecx, %rcx
               	movzbq	(%rbx,%rcx), %rcx
               	orq	%rcx, %rsi
               	decl	%edx
               	testl	%edx, %edx
               	jge	<addr>
               	imull	%r8d, %r10d
               	xorl	%edx, %edx
               	cmpl	%r8d, %edx
               	jge	<addr>
               	leal	(%r10,%rdx), %ecx
               	movslq	%ecx, %rdi
               	movl	%edx, %ecx
               	shll	$0x3, %ecx
               	movslq	%ecx, %rcx
               	shrxq	%rcx, %rsi, %rcx
               	movb	%cl, (%r14,%rdi)
               	incl	%edx
               	cmpl	%r8d, %edx
               	jl	<addr>
               	movl	%r15d, %ecx
               	shll	%ecx
               	leal	0x1(%rcx), %r10d
               	leal	(%r13,%r15), %edi
               	xorl	%esi, %esi
               	imull	%r8d, %edi
               	movq	%r9, %rdx
               	testl	%edx, %edx
               	jl	<addr>
               	shlq	$0x8, %rsi
               	leal	(%rdi,%rdx), %ecx
               	movslq	%ecx, %rcx
               	movzbq	(%r11,%rcx), %rcx
               	orq	%rcx, %rsi
               	decl	%edx
               	testl	%edx, %edx
               	jge	<addr>
               	imull	%r8d, %r10d
               	xorl	%edx, %edx
               	cmpl	%r8d, %edx
               	jge	<addr>
               	leal	(%r10,%rdx), %ecx
               	movslq	%ecx, %rdi
               	movl	%edx, %ecx
               	shll	$0x3, %ecx
               	movslq	%ecx, %rcx
               	shrxq	%rcx, %rsi, %rcx
               	movb	%cl, (%rax,%rdi)
               	incl	%edx
               	cmpl	%r8d, %edx
               	jl	<addr>
               	incl	%r15d
               	cmpl	%r12d, %r15d
               	jl	<addr>
               	addq	$0x1, -0x148(%rbp)
               	movq	-0x148(%rbp), %rcx
               	cmpl	$0x2, %ecx
               	jl	<addr>
               	leaq	0x440(%rsp), %rcx
               	movq	-0x160(%rbp), %rax
               	shlq	$0x5, %rax
               	addq	%rcx, %rax
               	vmovups	(%rax), %ymm1
               	vmovq	%xmm1, %rcx
               	xorq	-0x20(%rbp), %rcx
               	vpextrq	$0x1, %xmm1, %rax
               	xorq	-0x18(%rbp), %rax
               	orq	%rax, %rcx
               	vextracti128	$0x1, %ymm1, %xmm0
               	vmovq	%xmm0, %rax
               	xorq	-0x10(%rbp), %rax
               	orq	%rax, %rcx
               	vextracti128	$0x1, %ymm1, %xmm0
               	vzeroupper
               	vpextrq	$0x1, %xmm0, %rax
               	xorq	-0x8(%rbp), %rax
               	orq	%rax, %rcx
               	testq	%rcx, %rcx
               	jne	<addr>
               	addq	$0x1, %cs:-0x160(%rbp)
               	movq	-0x160(%rbp), %rcx
               	cmpl	$0x4, %ecx
               	jl	<addr>
               	xorl	%eax, %eax
               	jmp	<addr>
               	movl	$0x80, %eax
               	jmp	<addr>
               	movl	$0x40, %r10d
               	movq	%r10, -0x168(%rbp)
               	jmp	<addr>
               	movl	$0x20, %r10d
               	movq	%r10, -0x180(%rbp)
               	jmp	<addr>
               	vmovups	%ymm3, -0x208(%rbp)
               	leaq	-0x140(%rbp), %rdi
               	leaq	-0x120(%rbp), %rsi
               	movl	$0x4, %edx
               	xorl	%ecx, %ecx
               	xorl	%r8d, %r8d
               	leaq	-0x80(%rbp), %r9
               	vzeroupper
               	callq	<addr>
               	vmovups	-0x208(%rbp), %ymm3
               	vmovq	%xmm3, %rcx
               	xorq	-0x80(%rbp), %rcx
               	vpextrq	$0x1, %xmm3, %rax
               	xorq	-0x78(%rbp), %rax
               	orq	%rax, %rcx
               	vextracti128	$0x1, %ymm3, %xmm0
               	vmovq	%xmm0, %rax
               	xorq	-0x70(%rbp), %rax
               	orq	%rax, %rcx
               	vextracti128	$0x1, %ymm3, %xmm0
               	vpextrq	$0x1, %xmm0, %rax
               	xorq	-0x68(%rbp), %rax
               	orq	%rax, %rcx
               	testq	%rcx, %rcx
               	jne	<addr>
               	leaq	-0x140(%rbp), %rdi
               	leaq	-0x120(%rbp), %rsi
               	movl	$0x2, %edx
               	movl	$0x1, %ecx
               	xorl	%r8d, %r8d
               	leaq	-0x80(%rbp), %r9
               	vzeroupper
               	callq	<addr>
               	vmovups	-0x160(%rbp), %ymm1
               	vmovq	%xmm1, %rcx
               	xorq	-0x80(%rbp), %rcx
               	vpextrq	$0x1, %xmm1, %rax
               	xorq	-0x78(%rbp), %rax
               	orq	%rax, %rcx
               	vextracti128	$0x1, %ymm1, %xmm0
               	vmovq	%xmm0, %rax
               	xorq	-0x70(%rbp), %rax
               	orq	%rax, %rcx
               	vextracti128	$0x1, %ymm1, %xmm0
               	vpextrq	$0x1, %xmm0, %rax
               	xorq	-0x68(%rbp), %rax
               	orq	%rax, %rcx
               	testq	%rcx, %rcx
               	jne	<addr>
               	leaq	-0x140(%rbp), %rdi
               	leaq	-0x120(%rbp), %rsi
               	movl	$0x4, %edx
               	movl	$0x1, %ecx
               	xorl	%r8d, %r8d
               	leaq	-0x80(%rbp), %r9
               	vzeroupper
               	callq	<addr>
               	vmovups	-0x180(%rbp), %ymm1
               	vmovq	%xmm1, %rcx
               	xorq	-0x80(%rbp), %rcx
               	vpextrq	$0x1, %xmm1, %rax
               	xorq	-0x78(%rbp), %rax
               	orq	%rax, %rcx
               	vextracti128	$0x1, %ymm1, %xmm0
               	vmovq	%xmm0, %rax
               	xorq	-0x70(%rbp), %rax
               	orq	%rax, %rcx
               	vextracti128	$0x1, %ymm1, %xmm0
               	vpextrq	$0x1, %xmm0, %rax
               	xorq	-0x68(%rbp), %rax
               	orq	%rax, %rcx
               	testq	%rcx, %rcx
               	jne	<addr>
               	leaq	%cs:-0x140(%rbp), %rdi
               	leaq	-0x120(%rbp), %rsi
               	movl	$0x2, %edx
               	xorl	%ecx, %ecx
               	movl	$0x1, %r8d
               	leaq	-0x80(%rbp), %r9
               	vzeroupper
               	callq	<addr>
               	vmovups	-0x1a0(%rbp), %ymm1
               	vmovq	%xmm1, %rcx
               	xorq	-0x80(%rbp), %rcx
               	vpextrq	$0x1, %xmm1, %rax
               	xorq	-0x78(%rbp), %rax
               	orq	%rax, %rcx
               	vextracti128	$0x1, %ymm1, %xmm0
               	vmovq	%xmm0, %rax
               	xorq	-0x70(%rbp), %rax
               	orq	%rax, %rcx
               	vextracti128	$0x1, %ymm1, %xmm0
               	vpextrq	$0x1, %xmm0, %rax
               	xorq	-0x68(%rbp), %rax
               	orq	%rax, %rcx
               	testq	%rcx, %rcx
               	jne	<addr>
               	leaq	-0x140(%rbp), %rdi
               	leaq	-0x120(%rbp), %rsi
               	movl	$0x2, %edx
               	movl	$0x1, %ecx
               	movl	$0x1, %r8d
               	leaq	-0x80(%rbp), %r9
               	vzeroupper
               	callq	<addr>
               	vmovups	-0x1c0(%rbp), %ymm1
               	vmovq	%xmm1, %rcx
               	xorq	-0x80(%rbp), %rcx
               	vpextrq	$0x1, %xmm1, %rax
               	xorq	-0x78(%rbp), %rax
               	orq	%rax, %rcx
               	vextracti128	$0x1, %ymm1, %xmm0
               	vmovq	%xmm0, %rax
               	xorq	-0x70(%rbp), %rax
               	orq	%rax, %rcx
               	vextracti128	$0x1, %ymm1, %xmm0
               	vzeroupper
               	vpextrq	$0x1, %xmm0, %rax
               	xorq	-0x68(%rbp), %rax
               	orq	%rax, %rcx
               	testq	%rcx, %rcx
               	jne	<addr>
               	xorl	%eax, %eax
               	jmp	<addr>
               	movl	$0x8, %eax
               	jmp	<addr>
               	movl	$0x4, %r10d
               	movq	%r10, -0x148(%rbp)
               	jmp	<addr>
               	movl	$0x1, %eax
               	jmp	<addr>
               	movq	-0x168(%rbp), %rax
               	leaq	-0x240(%rbp), %rsp
               	popq	%rbx
               	popq	%r12
               	popq	%r13
               	popq	%r14
               	popq	%r15
               	leave
               	retq
