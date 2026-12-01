
avx2_lanes_and_low_lane_transfers_follow_the_sdm.x64:	file format elf64-x86-64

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

<check_moves>:
               	pushq	%rbp
               	movq	%rsp, %rbp
               	subq	$0x48, %rsp
               	pushq	%rbx
               	subq	$0x80, %rsp
               	andq	$-0x20, %rsp
               	movq	%rdi, %rbx
               	movups	(%rbx), %xmm1
               	movups	0x10(%rbx), %xmm2
               	vpextrb	$0x0, %xmm1, %eax
               	movsbq	%al, %rax
               	movsbq	%al, %rax
               	andq	$0xff, %rax
               	vmovd	%eax, %xmm0
               	vpbroadcastb	%xmm0, %ymm0
               	vmovups	%ymm0, (%rsp)
               	vpextrw	$0x0, %xmm1, %eax
               	movswq	%ax, %rax
               	movswq	%ax, %rax
               	vmovd	%eax, %xmm0
               	vpbroadcastw	%xmm0, %ymm0
               	vmovups	%ymm0, 0x20(%rsp)
               	vmovd	%xmm1, %eax
               	movslq	%eax, %rax
               	vmovd	%eax, %xmm0
               	vpbroadcastd	%xmm0, %ymm0
               	vmovups	%ymm0, 0x40(%rsp)
               	vmovq	%xmm1, %rax
               	vmovq	%rax, %xmm0
               	vpbroadcastq	%xmm0, %ymm0
               	vmovups	%ymm0, 0x60(%rsp)
               	xorl	%r11d, %r11d
               	movl	$0x1, %eax
               	shlxq	%r11, %rax, %rcx
               	leaq	(%rsp), %rax
               	movq	%r11, %rdx
               	shlq	$0x5, %rdx
               	addq	%rdx, %rax
               	vmovups	(%rax), %ymm0
               	vmovups	%ymm0, -0x20(%rbp)
               	xorl	%r10d, %r10d
               	movl	$0x20, %eax
               	cltd
               	idivl	%ecx
               	cmpl	%eax, %r10d
               	jge	<addr>
               	movq	%rcx, %rdi
               	imulq	%r10, %rdi
               	xorl	%eax, %eax
               	movq	%rax, %rdx
               	cmpl	%ecx, %eax
               	jge	<addr>
               	leaq	(%rdi,%rax), %r8
               	movslq	%r8d, %r8
               	movzbq	-0x20(%rbp,%r8), %r8
               	movq	%rax, %r9
               	shlq	$0x3, %r9
               	movslq	%r9d, %r9
               	shlxq	%r9, %r8, %r8
               	orq	%r8, %rdx
               	incq	%rax
               	cmpl	%ecx, %eax
               	jl	<addr>
               	xorl	%eax, %eax
               	movq	%rax, %rsi
               	nopw	(%rax,%rax)
               	cmpl	%ecx, %eax
               	jge	<addr>
               	movzbq	(%rbx,%rax), %rdi
               	movq	%rax, %r8
               	shlq	$0x3, %r8
               	movslq	%r8d, %r8
               	shlxq	%r8, %rdi, %rdi
               	orq	%rdi, %rsi
               	incq	%rax
               	nop
               	cmpl	%ecx, %eax
               	jl	<addr>
               	cmpq	%rsi, %rdx
               	jne	<addr>
               	incq	%r10
               	movl	$0x20, %eax
               	cltd
               	idivl	%ecx
               	nopl	(%rax,%rax)
               	cmpl	%eax, %r10d
               	jl	<addr>
               	incq	%r11
               	cmpl	$0x4, %r11d
               	jl	<addr>
               	vmovdqa	%xmm1, %xmm0
               	vinserti128	$0x1, %xmm2, %ymm0, %ymm0
               	vmovups	%ymm0, -0x20(%rbp)
               	vmovups	%ymm0, -0x40(%rbp)
               	movq	%rbx, %rsi
               	leaq	-0x20(%rbp), %rdi
               	movl	$0x20, %edx
               	vzeroupper
               	callq	<addr>
               	movslq	%eax, %rax
               	vmovups	-0x40(%rbp), %ymm0
               	testq	%rax, %rax
               	je	<addr>
               	movl	$0x1, %eax
               	leaq	-0x50(%rbp), %rsp
               	popq	%rbx
               	vzeroupper
               	leave
               	retq
               	vmovdqa	%xmm0, %xmm1
               	movups	%xmm1, (%rsp)
               	vextracti128	$0x1, %ymm0, %xmm0
               	movups	%xmm0, 0x10(%rsp)
               	movq	%rbx, %rsi
               	leaq	(%rsp), %rdi
               	movl	$0x10, %edx
               	vzeroupper
               	callq	<addr>
               	movslq	%eax, %rax
               	testq	%rax, %rax
               	jne	<addr>
               	leaq	(%rsp), %rax
               	leaq	0x10(%rax), %rdi
               	leaq	0x10(%rbx), %rsi
               	movl	$0x10, %edx
               	vzeroupper
               	callq	<addr>
               	movslq	%eax, %rax
               	testq	%rax, %rax
               	je	<addr>
               	movl	$0x1, %eax
               	leaq	-0x50(%rbp), %rsp
               	popq	%rbx
               	vzeroupper
               	leave
               	retq
               	xorl	%eax, %eax
               	vmovq	%rax, %xmm14
               	vmovups	%ymm14, -0x20(%rbp)
               	cmpb	$0x0, -0x20(%rbp,%rax)
               	jne	<addr>
               	incq	%rax
               	cmpl	$0x20, %eax
               	jl	<addr>
               	movl	$0xfffffffe, %r11d      # imm = 0xFFFFFFFE
               	vmovd	%r11d, %xmm0
               	vpbroadcastd	%xmm0, %ymm0
               	vmovups	%ymm0, -0x20(%rbp)
               	xorl	%eax, %eax
               	movq	%rax, %rcx
               	movzbq	-0x4(%rbp,%rax), %rsi
               	movq	%rax, %rdi
               	shlq	$0x3, %rdi
               	shlxq	%rdi, %rsi, %rsi
               	orq	%rsi, %rcx
               	incq	%rax
               	cmpl	$0x4, %eax
               	jl	<addr>
               	movl	$0xfffffffe, %r11d      # imm = 0xFFFFFFFE
               	cmpq	%r11, %rcx
               	movl	$0x1, %eax
               	jne	<addr>
               	xorl	%eax, %eax
               	movq	%rax, %rcx
               	movzbq	-0x20(%rbp,%rax), %rsi
               	movq	%rax, %rdi
               	shlq	$0x3, %rdi
               	shlxq	%rdi, %rsi, %rsi
               	orq	%rsi, %rcx
               	incq	%rax
               	nopl	(%rax)
               	cmpl	$0x4, %eax
               	jl	<addr>
               	movl	$0xfffffffe, %r11d      # imm = 0xFFFFFFFE
               	movq	%rcx, %rax
               	cmpq	%r11, %rcx
               	setne	%al
               	movzbq	%al, %rax
               	leaq	-0x50(%rbp), %rsp
               	popq	%rbx
               	vzeroupper
               	leave
               	retq
               	movl	$0x1, %eax
               	leaq	-0x50(%rbp), %rsp
               	popq	%rbx
               	vzeroupper
               	leave
               	retq
               	movl	$0x1, %eax
               	leaq	-0x50(%rbp), %rsp
               	popq	%rbx
               	vzeroupper
               	leave
               	retq

<check_low_lane>:
               	subq	$0x58, %rsp
               	pushq	%r14
               	pushq	%r13
               	pushq	%r12
               	pushq	%rbx
               	movq	%rdi, %r14
               	movsd	0x1(%r14), %xmm0
               	vmovq	%xmm0, %xmm0            # xmm0 = xmm0[0],zero
               	xorl	%ebx, %ebx
               	movups	%xmm0, 0x20(%rsp)
               	movl	0x3(%r14), %eax
               	vmovd	%eax, %xmm0
               	vpinsrd	$0x1, %ebx, %xmm0, %xmm0
               	vpinsrd	$0x2, %ebx, %xmm0, %xmm0
               	vpinsrd	$0x3, %ebx, %xmm0, %xmm0
               	movups	%xmm0, 0x30(%rsp)
               	movzwq	0x5(%r14), %rax
               	movswq	%ax, %rax
               	vpinsrw	$0x0, %eax, %xmm0, %xmm0
               	vpinsrw	$0x1, %ebx, %xmm0, %xmm0
               	vpinsrw	$0x2, %ebx, %xmm0, %xmm0
               	vpinsrw	$0x3, %ebx, %xmm0, %xmm0
               	vpinsrw	$0x4, %ebx, %xmm0, %xmm0
               	vpinsrw	$0x5, %ebx, %xmm0, %xmm0
               	vpinsrw	$0x6, %ebx, %xmm0, %xmm0
               	vpinsrw	$0x7, %ebx, %xmm0, %xmm0
               	movups	%xmm0, 0x40(%rsp)
               	leaq	0x1(%r14), %r13
               	movl	$0x8, %eax
               	sarxq	%rbx, %rax, %r12
               	leaq	0x20(%rsp), %rax
               	movq	%rbx, %rcx
               	shlq	$0x4, %rcx
               	addq	%rcx, %rax
               	movups	(%rax), %xmm0
               	movups	%xmm0, 0x58(%rsp)
               	movq	%rbx, %rax
               	shlq	%rax
               	leaq	(%r13,%rax), %rsi
               	movslq	%r12d, %rdx
               	leaq	0x58(%rsp), %rdi
               	callq	<addr>
               	movslq	%eax, %rax
               	testq	%rax, %rax
               	jne	<addr>
               	movslq	%r12d, %rax
               	cmpl	$0x10, %eax
               	jge	<addr>
               	cmpb	$0x0, 0x58(%rsp,%rax)
               	jne	<addr>
               	incq	%rax
               	cmpl	$0x10, %eax
               	jl	<addr>
               	incq	%rbx
               	nopl	(%rax,%rax)
               	cmpl	$0x3, %ebx
               	jl	<addr>
               	leaq	0x58(%rsp), %rcx
               	movabsq	$-0x5555555555555556, %rax # imm = 0xAAAAAAAAAAAAAAAA
               	movq	%rax, 0x58(%rsp)
               	movq	%rax, 0x60(%rsp)
               	movq	%rax, 0x68(%rsp)
               	movups	0x20(%rsp), %xmm0
               	vmovq	%xmm0, %rax
               	movq	%rax, 0x59(%rsp)
               	movups	0x30(%rsp), %xmm0
               	vmovd	%xmm0, %eax
               	movslq	%eax, %rax
               	movl	%eax, 0x63(%rsp)
               	movups	0x40(%rsp), %xmm0
               	vpextrw	$0x0, %xmm0, %eax
               	movswq	%ax, %rax
               	andq	$0xffff, %rax           # imm = 0xFFFF
               	movw	%ax, 0x69(%rsp)
               	leaq	0x1(%rcx), %rdi
               	leaq	0x1(%r14), %rsi
               	movl	$0x8, %edx
               	callq	<addr>
               	movslq	%eax, %rax
               	movl	$0x1, %ecx
               	testq	%rax, %rax
               	jne	<addr>
               	movzbq	0x58(%rsp), %rax
               	cmpl	$0xaa, %eax
               	setne	%al
               	movzbq	%al, %rax
               	testq	%rax, %rax
               	jne	<addr>
               	movzbq	0x61(%rsp), %rax
               	cmpl	$0xaa, %eax
               	setne	%al
               	movzbq	%al, %rax
               	testq	%rax, %rax
               	jne	<addr>
               	leaq	0x58(%rsp), %rax
               	leaq	0xb(%rax), %rdi
               	leaq	0x3(%r14), %rsi
               	movl	$0x4, %edx
               	callq	<addr>
               	movslq	%eax, %rax
               	testq	%rax, %rax
               	setne	%cl
               	movzbq	%cl, %rcx
               	movl	$0x1, %eax
               	testq	%rcx, %rcx
               	jne	<addr>
               	movzbq	0x67(%rsp), %rcx
               	cmpl	$0xaa, %ecx
               	setne	%cl
               	movzbq	%cl, %rcx
               	testq	%rcx, %rcx
               	jne	<addr>
               	leaq	0x58(%rsp), %rax
               	leaq	0x11(%rax), %rdi
               	leaq	0x5(%r14), %rsi
               	movl	$0x2, %edx
               	callq	<addr>
               	movslq	%eax, %rax
               	testq	%rax, %rax
               	setne	%al
               	movzbq	%al, %rax
               	movl	$0x1, %ecx
               	testq	%rax, %rax
               	jne	<addr>
               	movzbq	0x6b(%rsp), %rax
               	cmpl	$0xaa, %eax
               	setne	%cl
               	movzbq	%cl, %rcx
               	movq	%rcx, %rax
               	popq	%rbx
               	popq	%r12
               	popq	%r13
               	popq	%r14
               	addq	$0x58, %rsp
               	retq
               	movq	%rax, %rcx
               	jmp	<addr>
               	movq	%rcx, %rax
               	jmp	<addr>
               	movq	%rcx, %rax
               	jmp	<addr>
               	movl	$0x1, %eax
               	popq	%rbx
               	popq	%r12
               	popq	%r13
               	popq	%r14
               	addq	$0x58, %rsp
               	retq
               	movl	$0x1, %eax
               	popq	%rbx
               	popq	%r12
               	popq	%r13
               	popq	%r14
               	addq	$0x58, %rsp
               	retq

<find16>:
               	andq	$0xffff, %rsi           # imm = 0xFFFF
               	vmovd	%esi, %xmm0
               	vpextrw	$0x0, %xmm0, %eax
               	movswq	%ax, %rax
               	movswq	%ax, %rax
               	vmovd	%eax, %xmm0
               	vpbroadcastw	%xmm0, %ymm0
               	xorl	%eax, %eax
               	leaq	0x10(%rax), %rcx
               	movq	%rax, %rdx
               	shlq	%rdx
               	addq	%rdi, %rdx
               	vmovups	(%rdx), %ymm1
               	vpcmpeqw	%ymm0, %ymm1, %ymm1
               	vpmovmskb	%ymm1, %edx
               	nopl	(%rax)
               	testl	%edx, %edx
               	jne	<addr>
               	movq	%rcx, %rax
               	leaq	0x10(%rax), %rcx
               	cmpl	$0x28, %ecx
               	jbe	<addr>
               	cmpl	$0x28, %eax
               	jae	<addr>
               	movzwq	(%rdi,%rax,2), %rcx
               	nopw	(%rax,%rax)
               	cmpl	%esi, %ecx
               	je	<addr>
               	incq	%rax
               	cmpl	$0x28, %eax
               	jb	<addr>
               	xorl	%eax, %eax
               	vzeroupper
               	retq
               	shlq	%rax
               	addq	%rdi, %rax
               	vzeroupper
               	retq
               	shlq	%rax
               	leaq	(%rdi,%rax), %rcx
               	movl	$0x20, %r11d
               	bsfl	%edx, %eax
               	cmovel	%r11d, %eax
               	sarq	%rax
               	shlq	%rax
               	addq	%rcx, %rax
               	vzeroupper
               	retq

<main>:
               	pushq	%rbp
               	movq	%rsp, %rbp
               	subq	$0xb8, %rsp
               	pushq	%r15
               	pushq	%r14
               	pushq	%r13
               	pushq	%r12
               	pushq	%rbx
               	subq	$0x200, %rsp            # imm = 0x200
               	andq	$-0x20, %rsp
               	xorl	%r15d, %r15d
               	xorl	%ecx, %ecx
               	jmp	<addr>
               	movb	%al, -0xb0(%rbp,%rcx)
               	incq	%rcx
               	cmpl	$0x20, %ecx
               	jge	<addr>
               	movq	<rip>, %rax # <addr>
               	movq	%rax, %rsi
               	shrq	$0xc, %rsi
               	xorq	%rsi, %rax
               	movq	%rax, %rsi
               	shlq	$0x19, %rsi
               	xorq	%rsi, %rax
               	movq	%rax, %rsi
               	shrq	$0x1b, %rsi
               	xorq	%rsi, %rax
               	movq	%rax, <rip> # <addr>
               	movabsq	$0x2545f4914f6cdd1d, %r11 # imm = 0x2545F4914F6CDD1D
               	imulq	%r11, %rax
               	movq	%rax, %rsi
               	shrq	$0x3c, %rsi
               	nopw	(%rax,%rax)
               	cmpl	$0x4, %esi
               	jae	<addr>
               	leaq	<rip>, %rsi # <addr>
               	shrq	$0x3a, %rax
               	andq	$0x3, %rax
               	movzbq	(%rsi,%rax), %rax
               	jmp	<addr>
               	shrq	$0x18, %rax
               	andq	$0xff, %rax
               	jmp	<addr>
               	xorl	%ecx, %ecx
               	jmp	<addr>
               	movb	%al, -0x90(%rbp,%rcx)
               	incq	%rcx
               	nopl	(%rax,%rax)
               	cmpl	$0x20, %ecx
               	jge	<addr>
               	movq	<rip>, %rax # <addr>
               	movq	%rax, %rsi
               	shrq	$0xc, %rsi
               	xorq	%rsi, %rax
               	movq	%rax, %rsi
               	shlq	$0x19, %rsi
               	xorq	%rsi, %rax
               	movq	%rax, %rsi
               	shrq	$0x1b, %rsi
               	xorq	%rsi, %rax
               	movq	%rax, <rip> # <addr>
               	movabsq	$0x2545f4914f6cdd1d, %r11 # imm = 0x2545F4914F6CDD1D
               	imulq	%r11, %rax
               	movq	%rax, %rsi
               	shrq	$0x3c, %rsi
               	cmpl	$0x4, %esi
               	jae	<addr>
               	leaq	<rip>, %rsi # <addr>
               	shrq	$0x3a, %rax
               	andq	$0x3, %rax
               	movzbq	(%rsi,%rax), %rax
               	jmp	<addr>
               	shrq	$0x18, %rax
               	andq	$0xff, %rax
               	jmp	<addr>
               	nopw	(%rax,%rax)
               	testb	$0x1, %r15b
               	je	<addr>
               	leaq	-0x90(%rbp), %rax
               	addq	$0x8, %rax
               	leaq	-0xb0(%rbp), %rcx
               	addq	$0x8, %rcx
               	movq	(%rcx), %r10
               	movq	%r10, (%rax)
               	vmovups	-0xb0(%rbp), %ymm0
               	vmovups	-0x90(%rbp), %ymm1
               	vpaddb	%ymm1, %ymm0, %ymm2
               	vmovups	%ymm2, (%rsp)
               	vpaddw	%ymm1, %ymm0, %ymm2
               	vmovups	%ymm2, 0x20(%rsp)
               	vpaddd	%ymm1, %ymm0, %ymm2
               	vmovups	%ymm2, 0x40(%rsp)
               	vpaddq	%ymm1, %ymm0, %ymm2
               	vmovups	%ymm2, 0x60(%rsp)
               	vpsubb	%ymm1, %ymm0, %ymm2
               	vmovups	%ymm2, 0x80(%rsp)
               	vpsubw	%ymm1, %ymm0, %ymm2
               	vmovups	%ymm2, 0xa0(%rsp)
               	vpsubd	%ymm1, %ymm0, %ymm2
               	vmovups	%ymm2, 0xc0(%rsp)
               	vpsubq	%ymm1, %ymm0, %ymm2
               	vmovups	%ymm2, 0xe0(%rsp)
               	vpcmpeqb	%ymm1, %ymm0, %ymm2
               	vmovups	%ymm2, 0x100(%rsp)
               	vpcmpeqw	%ymm1, %ymm0, %ymm2
               	vmovups	%ymm2, 0x120(%rsp)
               	vpcmpeqd	%ymm1, %ymm0, %ymm2
               	vmovups	%ymm2, 0x140(%rsp)
               	vpcmpeqq	%ymm1, %ymm0, %ymm2
               	vmovups	%ymm2, 0x160(%rsp)
               	xorl	%r13d, %r13d
               	movl	$0x1, %eax
               	movq	%r13, %rcx
               	andq	$0x3, %rcx
               	shlxq	%rcx, %rax, %rcx
               	leaq	(%rsp), %rax
               	movq	%r13, %rdx
               	shlq	$0x5, %rdx
               	addq	%rdx, %rax
               	vmovups	(%rax), %ymm2
               	vmovups	%ymm2, -0x70(%rbp)
               	movq	%rcx, %rax
               	shlq	$0x3, %rax
               	movslq	%eax, %rax
               	movl	$0x1, %edx
               	shlxq	%rax, %rdx, %rax
               	leaq	-0x1(%rax), %r14
               	xorl	%ebx, %ebx
               	movl	$0x20, %eax
               	cltd
               	idivl	%ecx
               	cmpl	%eax, %ebx
               	jge	<addr>
               	movq	%rcx, %rsi
               	imulq	%rbx, %rsi
               	xorl	%eax, %eax
               	movq	%rax, %rdx
               	cmpl	%ecx, %eax
               	jge	<addr>
               	leaq	(%rsi,%rax), %r9
               	movslq	%r9d, %r9
               	movzbq	-0xb0(%rbp,%r9), %r9
               	movq	%rax, %r10
               	shlq	$0x3, %r10
               	movslq	%r10d, %r10
               	shlxq	%r10, %r9, %r9
               	orq	%r9, %rdx
               	incq	%rax
               	cmpl	%ecx, %eax
               	jl	<addr>
               	movq	%rcx, %r9
               	imulq	%rbx, %r9
               	xorl	%eax, %eax
               	movq	%rax, %rsi
               	nopl	(%rax)
               	cmpl	%ecx, %eax
               	jge	<addr>
               	leaq	(%r9,%rax), %r10
               	movslq	%r10d, %r10
               	movzbq	-0x90(%rbp,%r10), %r10
               	movq	%rax, %r11
               	shlq	$0x3, %r11
               	movslq	%r11d, %r11
               	shlxq	%r11, %r10, %r10
               	orq	%r10, %rsi
               	incq	%rax
               	cmpl	%ecx, %eax
               	jl	<addr>
               	cmpl	$0x4, %r13d
               	jge	<addr>
               	leaq	(%rdx,%rsi), %r12
               	movq	%rcx, %r9
               	imulq	%rbx, %r9
               	xorl	%eax, %eax
               	movq	%rax, %rdx
               	cmpl	%ecx, %eax
               	jge	<addr>
               	leaq	(%r9,%rax), %r10
               	movslq	%r10d, %r10
               	movzbq	-0x70(%rbp,%r10), %r10
               	movq	%rax, %r11
               	shlq	$0x3, %r11
               	movslq	%r11d, %r11
               	shlxq	%r11, %r10, %r10
               	orq	%r10, %rdx
               	incq	%rax
               	cmpl	%ecx, %eax
               	jl	<addr>
               	cmpl	$0x8, %ecx
               	jne	<addr>
               	movq	$-0x1, %rax
               	andq	%rax, %r12
               	cmpq	%r12, %rdx
               	je	<addr>
               	jmp	<addr>
               	movq	%r14, %rax
               	jmp	<addr>
               	cmpl	$0x8, %r13d
               	jge	<addr>
               	movq	%rdx, %r12
               	subq	%rsi, %r12
               	nopl	(%rax,%rax)
               	jmp	<addr>
               	movq	$-0x1, %r12
               	xorl	%eax, %eax
               	cmpq	%rsi, %rdx
               	cmovneq	%rax, %r12
               	jmp	<addr>
               	incq	%rbx
               	movl	$0x20, %eax
               	cltd
               	idivl	%ecx
               	cmpl	%eax, %ebx
               	jl	<addr>
               	incq	%r13
               	cmpl	$0xc, %r13d
               	jl	<addr>
               	vpand	%ymm1, %ymm0, %ymm2
               	vmovups	%ymm2, 0x180(%rsp)
               	vpandn	%ymm1, %ymm0, %ymm2
               	vmovups	%ymm2, 0x1a0(%rsp)
               	vpor	%ymm1, %ymm0, %ymm2
               	vmovups	%ymm2, 0x1c0(%rsp)
               	vpxor	%ymm1, %ymm0, %ymm2
               	vmovups	%ymm2, 0x1e0(%rsp)
               	xorl	%edx, %edx
               	leaq	0x180(%rsp), %rax
               	movq	%rdx, %rcx
               	shlq	$0x5, %rcx
               	addq	%rcx, %rax
               	vmovups	(%rax), %ymm2
               	vmovups	%ymm2, -0x20(%rbp)
               	xorl	%eax, %eax
               	testl	%edx, %edx
               	jne	<addr>
               	movzbq	-0xb0(%rbp,%rax), %rcx
               	movzbq	-0x90(%rbp,%rax), %r9
               	andq	%r9, %rcx
               	movzbq	-0x20(%rbp,%rax), %r9
               	cmpl	%ecx, %r9d
               	je	<addr>
               	jmp	<addr>
               	nopw	(%rax,%rax)
               	cmpl	$0x1, %edx
               	jne	<addr>
               	movzbq	-0xb0(%rbp,%rax), %rcx
               	xorq	$-0x1, %rcx
               	andq	$0xff, %rcx
               	movzbq	-0x90(%rbp,%rax), %r9
               	andq	%r9, %rcx
               	jmp	<addr>
               	cmpl	$0x2, %edx
               	jne	<addr>
               	movzbq	-0xb0(%rbp,%rax), %rcx
               	movzbq	-0x90(%rbp,%rax), %r9
               	orq	%r9, %rcx
               	jmp	<addr>
               	movzbq	-0xb0(%rbp,%rax), %rcx
               	movzbq	-0x90(%rbp,%rax), %r9
               	xorq	%r9, %rcx
               	movzbq	-0x20(%rbp,%rax), %r9
               	cmpl	%ecx, %r9d
               	jne	<addr>
               	incq	%rax
               	cmpl	$0x20, %eax
               	jl	<addr>
               	incq	%rdx
               	nopl	(%rax)
               	cmpl	$0x4, %edx
               	jl	<addr>
               	xorl	%eax, %eax
               	movq	%rax, %rdx
               	movzbq	-0xb0(%rbp,%rax), %rcx
               	shrq	$0x7, %rcx
               	shlxq	%rax, %rcx, %rcx
               	orq	%rdx, %rcx
               	leaq	0x1(%rax), %rsi
               	movzbq	-0xaf(%rbp,%rax), %rdx
               	shrq	$0x7, %rdx
               	shlxq	%rsi, %rdx, %rdx
               	orq	%rdx, %rcx
               	leaq	0x2(%rax), %rsi
               	movzbq	-0xae(%rbp,%rax), %rdx
               	shrq	$0x7, %rdx
               	shlxq	%rsi, %rdx, %rdx
               	orq	%rdx, %rcx
               	leaq	0x3(%rax), %rsi
               	movzbq	-0xad(%rbp,%rax), %rdx
               	shrq	$0x7, %rdx
               	shlxq	%rsi, %rdx, %rdx
               	orq	%rcx, %rdx
               	addq	$0x4, %rax
               	cmpl	$0x20, %eax
               	jl	<addr>
               	vpmovmskb	%ymm0, %eax
               	nopl	(%rax,%rax)
               	cmpl	%edx, %eax
               	jne	<addr>
               	movl	$0x1, %edx
               	xorl	%eax, %eax
               	movzbq	-0xb0(%rbp,%rax), %rcx
               	movzbq	-0x90(%rbp,%rax), %rsi
               	andq	%rsi, %rcx
               	testl	%ecx, %ecx
               	sete	%cl
               	movzbq	%cl, %rcx
               	andq	%rdx, %rcx
               	movzbq	-0xaf(%rbp,%rax), %rdx
               	movzbq	-0x8f(%rbp,%rax), %rsi
               	andq	%rsi, %rdx
               	testl	%edx, %edx
               	sete	%dl
               	movzbq	%dl, %rdx
               	andq	%rdx, %rcx
               	movzbq	-0xae(%rbp,%rax), %rdx
               	movzbq	-0x8e(%rbp,%rax), %rsi
               	andq	%rsi, %rdx
               	testl	%edx, %edx
               	sete	%dl
               	movzbq	%dl, %rdx
               	andq	%rdx, %rcx
               	movzbq	-0xad(%rbp,%rax), %rdx
               	movzbq	-0x8d(%rbp,%rax), %rsi
               	andq	%rsi, %rdx
               	testl	%edx, %edx
               	sete	%dl
               	movzbq	%dl, %rdx
               	andq	%rcx, %rdx
               	addq	$0x4, %rax
               	nopl	(%rax,%rax)
               	cmpl	$0x20, %eax
               	jl	<addr>
               	vpand	%ymm1, %ymm0, %ymm0
               	vmovq	%xmm0, %rax
               	vpextrq	$0x1, %xmm0, %rcx
               	orq	%rcx, %rax
               	vextracti128	$0x1, %ymm0, %xmm1
               	vmovq	%xmm1, %rcx
               	orq	%rcx, %rax
               	vextracti128	$0x1, %ymm0, %xmm0
               	vpextrq	$0x1, %xmm0, %rcx
               	orq	%rcx, %rax
               	testq	%rax, %rax
               	sete	%al
               	movzbq	%al, %rax
               	cmpl	%edx, %eax
               	jne	<addr>
               	leaq	-0xb0(%rbp), %rdi
               	vzeroupper
               	callq	<addr>
               	nopw	(%rax,%rax)
               	testl	%eax, %eax
               	jne	<addr>
               	leaq	-0xb0(%rbp), %rdi
               	vzeroupper
               	callq	<addr>
               	testl	%eax, %eax
               	jne	<addr>
               	incq	%r15
               	cmpl	$0xc8, %r15d
               	jl	<addr>
               	xorl	%eax, %eax
               	movl	$0x28, %ecx
               	cmpq	$0x20, %rcx
               	jl	<addr>
               	movq	%rcx, %rax
               	andq	$-0x10, %rax
               	movq	%rax, %rdx
               	shlq	%rdx
               	leaq	-0x50(%rbp), %rsi
               	xorl	%ecx, %ecx
               	vpxor	%xmm0, %xmm0, %xmm0
               	movl	$0x1, %edi
               	vextracti128	$0x0, %ymm0, %xmm15
               	vpinsrw	$0x1, %edi, %xmm15, %xmm15
               	vinserti128	$0x0, %xmm15, %ymm0, %ymm0
               	movl	$0x2, %edi
               	vextracti128	$0x0, %ymm0, %xmm15
               	vpinsrw	$0x2, %edi, %xmm15, %xmm15
               	vinserti128	$0x0, %xmm15, %ymm0, %ymm0
               	movl	$0x3, %edi
               	vextracti128	$0x0, %ymm0, %xmm15
               	vpinsrw	$0x3, %edi, %xmm15, %xmm15
               	vinserti128	$0x0, %xmm15, %ymm0, %ymm0
               	movl	$0x4, %edi
               	vextracti128	$0x0, %ymm0, %xmm15
               	vpinsrw	$0x4, %edi, %xmm15, %xmm15
               	vinserti128	$0x0, %xmm15, %ymm0, %ymm0
               	movl	$0x5, %edi
               	vextracti128	$0x0, %ymm0, %xmm15
               	vpinsrw	$0x5, %edi, %xmm15, %xmm15
               	vinserti128	$0x0, %xmm15, %ymm0, %ymm0
               	movl	$0x6, %edi
               	vextracti128	$0x0, %ymm0, %xmm15
               	vpinsrw	$0x6, %edi, %xmm15, %xmm15
               	vinserti128	$0x0, %xmm15, %ymm0, %ymm0
               	movl	$0x7, %edi
               	vextracti128	$0x0, %ymm0, %xmm15
               	vpinsrw	$0x7, %edi, %xmm15, %xmm15
               	vinserti128	$0x0, %xmm15, %ymm0, %ymm0
               	movl	$0x8, %edi
               	vextracti128	$0x1, %ymm0, %xmm15
               	vpinsrw	$0x0, %edi, %xmm15, %xmm15
               	vinserti128	$0x1, %xmm15, %ymm0, %ymm0
               	movl	$0x9, %edi
               	vextracti128	$0x1, %ymm0, %xmm15
               	vpinsrw	$0x1, %edi, %xmm15, %xmm15
               	vinserti128	$0x1, %xmm15, %ymm0, %ymm0
               	movl	$0xa, %edi
               	vextracti128	$0x1, %ymm0, %xmm15
               	vpinsrw	$0x2, %edi, %xmm15, %xmm15
               	vinserti128	$0x1, %xmm15, %ymm0, %ymm0
               	movl	$0xb, %edi
               	vextracti128	$0x1, %ymm0, %xmm15
               	vpinsrw	$0x3, %edi, %xmm15, %xmm15
               	vinserti128	$0x1, %xmm15, %ymm0, %ymm0
               	movl	$0xc, %edi
               	vextracti128	$0x1, %ymm0, %xmm15
               	vpinsrw	$0x4, %edi, %xmm15, %xmm15
               	vinserti128	$0x1, %xmm15, %ymm0, %ymm0
               	movl	$0xd, %edi
               	vextracti128	$0x1, %ymm0, %xmm15
               	vpinsrw	$0x5, %edi, %xmm15, %xmm15
               	vinserti128	$0x1, %xmm15, %ymm0, %ymm0
               	movl	$0xe, %edi
               	vextracti128	$0x1, %ymm0, %xmm15
               	vpinsrw	$0x6, %edi, %xmm15, %xmm15
               	vinserti128	$0x1, %xmm15, %ymm0, %ymm0
               	movl	$0xf, %edi
               	vextracti128	$0x1, %ymm0, %xmm15
               	vpinsrw	$0x7, %edi, %xmm15, %xmm15
               	vinserti128	$0x1, %xmm15, %ymm0, %ymm0
               	movl	$0x10, %r11d
               	vmovd	%r11d, %xmm1
               	vpbroadcastw	%xmm1, %ymm1
               	movl	$0x100, %r11d           # imm = 0x100
               	vmovd	%r11d, %xmm2
               	vpbroadcastw	%xmm2, %ymm2
               	vpaddw	%ymm2, %ymm0, %ymm3
               	leaq	(%rsi,%rcx), %rdi
               	vmovups	%ymm3, (%rdi)
               	vpaddw	%ymm1, %ymm0, %ymm0
               	addq	$0x20, %rcx
               	cmpq	%rdx, %rcx
               	jne	<addr>
               	nopw	(%rax,%rax)
               	cmpl	$0x28, %eax
               	jge	<addr>
               	leaq	0x100(%rax), %rdx
               	movw	%dx, -0x50(%rbp,%rax,2)
               	incq	%rax
               	cmpl	$0x28, %eax
               	jl	<addr>
               	leaq	-0x50(%rbp), %rdi
               	movl	$0x115, %esi            # imm = 0x115
               	movl	$0x28, %edx
               	vzeroupper
               	callq	<addr>
               	leaq	-0x50(%rbp), %rdi
               	leaq	0x2a(%rdi), %rcx
               	cmpq	%rcx, %rax
               	je	<addr>
               	movl	$0xaf, %eax
               	leaq	-0xe0(%rbp), %rsp
               	popq	%rbx
               	popq	%r12
               	popq	%r13
               	popq	%r14
               	popq	%r15
               	vzeroupper
               	leave
               	retq
               	movl	$0x127, %esi            # imm = 0x127
               	movl	$0x28, %edx
               	vzeroupper
               	callq	<addr>
               	leaq	-0x50(%rbp), %rdi
               	leaq	0x4e(%rdi), %rcx
               	cmpq	%rcx, %rax
               	je	<addr>
               	movl	$0xb0, %eax
               	leaq	-0xe0(%rbp), %rsp
               	popq	%rbx
               	popq	%r12
               	popq	%r13
               	popq	%r14
               	popq	%r15
               	vzeroupper
               	leave
               	retq
               	movl	$0x21, %esi
               	movl	$0x28, %edx
               	vzeroupper
               	callq	<addr>
               	testq	%rax, %rax
               	je	<addr>
               	movl	$0xb1, %eax
               	leaq	-0xe0(%rbp), %rsp
               	popq	%rbx
               	popq	%r12
               	popq	%r13
               	popq	%r14
               	popq	%r15
               	vzeroupper
               	leave
               	retq
               	xorl	%eax, %eax
               	leaq	-0xe0(%rbp), %rsp
               	popq	%rbx
               	popq	%r12
               	popq	%r13
               	popq	%r14
               	popq	%r15
               	vzeroupper
               	leave
               	retq
               	movl	$0xaa, %eax
               	leaq	-0xe0(%rbp), %rsp
               	popq	%rbx
               	popq	%r12
               	popq	%r13
               	popq	%r14
               	popq	%r15
               	vzeroupper
               	leave
               	retq
               	movl	$0xa9, %eax
               	leaq	-0xe0(%rbp), %rsp
               	popq	%rbx
               	popq	%r12
               	popq	%r13
               	popq	%r14
               	popq	%r15
               	vzeroupper
               	leave
               	retq
               	movl	$0xa8, %eax
               	leaq	-0xe0(%rbp), %rsp
               	popq	%rbx
               	popq	%r12
               	popq	%r13
               	popq	%r14
               	popq	%r15
               	vzeroupper
               	leave
               	retq
