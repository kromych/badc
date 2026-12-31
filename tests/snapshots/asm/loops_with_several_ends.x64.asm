
loops_with_several_ends.x64:	file format elf64-x86-64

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

<add_checked>:
               	xorl	%eax, %eax
               	cmpq	$0x8, %rdx
               	setae	%r8b
               	movzbq	%r8b, %r8
               	cmpq	%rdx, %rcx
               	movq	%rdx, %r9
               	cmovbq	%rcx, %r9
               	cmpq	$0x8, %r9
               	setae	%r10b
               	movzbq	%r10b, %r10
               	andq	%r10, %r8
               	testq	%r8, %r8
               	je	<addr>
               	andq	$-0x8, %r9
               	movq	%r9, %r11
               	shlq	$0x3, %r11
               	leaq	(%rdi,%r11), %r8
               	leaq	(%rsi,%r11), %r10
               	cmpq	%rsi, %r8
               	setbe	%r8b
               	movzbq	%r8b, %r8
               	cmpq	%rdi, %r10
               	setbe	%r10b
               	movzbq	%r10b, %r10
               	orq	%r10, %r8
               	testq	%r8, %r8
               	je	<addr>
               	xorl	%r8d, %r8d
               	leaq	(%rdi,%r8), %rax
               	vmovups	(%rax), %ymm0
               	vmovups	0x20(%rax), %ymm1
               	leaq	(%rsi,%r8), %r10
               	vaddpd	(%r10), %ymm0, %ymm0
               	vaddpd	0x20(%r10), %ymm1, %ymm1
               	vmovups	%ymm0, (%rax)
               	vmovups	%ymm1, 0x20(%rax)
               	addq	$0x40, %r8
               	cmpq	%r11, %r8
               	jne	<addr>
               	vzeroupper
               	movq	%r9, %rax
               	cmpq	%rdx, %rax
               	jae	<addr>
               	nopl	(%rax)
               	cmpq	%rcx, %rax
               	jae	<addr>
               	vmovq	(%rdi,%rax,8), %xmm0
               	vaddsd	(%rsi,%rax,8), %xmm0, %xmm0
               	vmovsd	%xmm0, (%rdi,%rax,8)
               	incq	%rax
               	cmpq	%rdx, %rax
               	jb	<addr>
               	retq

<scale_through>:
               	xorl	%eax, %eax
               	cmpq	$0x8, %rsi
               	setae	%cl
               	movzbq	%cl, %rcx
               	cmpq	%rsi, %rdx
               	movq	%rsi, %r8
               	cmovbq	%rdx, %r8
               	cmpq	$0x8, %r8
               	setae	%r9b
               	movzbq	%r9b, %r9
               	andq	%r9, %rcx
               	testq	%rcx, %rcx
               	je	<addr>
               	movq	%r8, %rax
               	andq	$-0x8, %rax
               	movq	%rax, %r9
               	shlq	$0x3, %r9
               	xorl	%ecx, %ecx
               	vmovsd	<rip>, %xmm0 # <addr>
               	vbroadcastsd	%xmm0, %ymm0
               	leaq	(%rdi,%rcx), %r8
               	vmulpd	(%r8), %ymm0, %ymm1
               	vmulpd	0x20(%r8), %ymm0, %ymm2
               	vmovups	%ymm1, (%r8)
               	vmovups	%ymm2, 0x20(%r8)
               	addq	$0x40, %rcx
               	cmpq	%r9, %rcx
               	jne	<addr>
               	vzeroupper
               	cmpq	%rsi, %rax
               	jae	<addr>
               	vmovq	(%rdi,%rax,8), %xmm0
               	vmulsd	<rip>, %xmm0, %xmm0 # <addr>
               	vmovsd	%xmm0, (%rdi,%rax,8)
               	cmpq	%rdx, %rax
               	je	<addr>
               	incq	%rax
               	cmpq	%rsi, %rax
               	jb	<addr>
               	retq

<neighbors>:
               	subq	$0x30, %rsp
               	pushq	%r14
               	pushq	%rbp
               	pushq	%rbx
               	cmpq	%rcx, %rdx
               	setb	%r9b
               	movzbq	%r9b, %r9
               	movq	%rcx, %rax
               	subq	%rdx, %rax
               	cmpq	$0x8, %rax
               	setae	%r10b
               	movzbq	%r10b, %r10
               	andq	%r10, %r9
               	leaq	-0x1(%rdx), %r10
               	movq	%r8, %r11
               	subq	%r10, %r11
               	xorl	%ebx, %ebx
               	cmpq	%r8, %r10
               	movq	%rbx, %r10
               	cmovbeq	%r11, %r10
               	cmpq	%rax, %r10
               	cmovbq	%r10, %rax
               	leaq	0x1(%rdx), %r10
               	movq	%r8, %r11
               	subq	%r10, %r11
               	cmpq	%r8, %r10
               	movq	%rbx, %r10
               	cmovbeq	%r11, %r10
               	cmpq	%rax, %r10
               	cmovbq	%r10, %rax
               	cmpq	$0x8, %rax
               	setae	%r10b
               	movzbq	%r10b, %r10
               	andq	%r10, %r9
               	testq	%r9, %r9
               	je	<addr>
               	andq	$-0x8, %rax
               	movq	%rax, %r10
               	shlq	$0x3, %r10
               	movq	%rdx, %r9
               	shlq	$0x3, %r9
               	leaq	(%rsi,%r9), %r11
               	leaq	-0x8(%r11), %rbx
               	leaq	(%rsi,%r9), %r11
               	leaq	0x8(%r11), %rbp
               	leaq	(%rdi,%r9), %r11
               	leaq	(%r11,%r10), %r9
               	leaq	(%rbx,%r10), %r14
               	cmpq	%rbx, %r9
               	setbe	%r9b
               	movzbq	%r9b, %r9
               	cmpq	%r11, %r14
               	setbe	%r14b
               	movzbq	%r14b, %r14
               	orq	%r14, %r9
               	leaq	(%r11,%r10), %r14
               	movq	%r11, 0x30(%rsp)
               	leaq	(%rbp,%r10), %r11
               	movq	%r11, 0x38(%rsp)
               	cmpq	%rbp, %r14
               	setbe	%bpl
               	movzbq	%bpl, %rbp
               	movq	0x30(%rsp), %r11
               	movq	0x38(%rsp), %r14
               	cmpq	%r11, %r14
               	setbe	%r14b
               	movzbq	%r14b, %r14
               	orq	%r14, %rbp
               	andq	%rbp, %r9
               	testq	%r9, %r9
               	je	<addr>
               	addq	%rax, %rdx
               	xorl	%eax, %eax
               	leaq	(%rbx,%rax), %r9
               	vmovups	(%r9), %ymm0
               	vmovups	0x20(%r9), %ymm1
               	vsubpd	0x10(%r9), %ymm0, %ymm0
               	vsubpd	0x30(%r9), %ymm1, %ymm1
               	leaq	(%r11,%rax), %r9
               	vmovups	%ymm0, (%r9)
               	vmovups	%ymm1, 0x20(%r9)
               	addq	$0x40, %rax
               	cmpq	%r10, %rax
               	jne	<addr>
               	vzeroupper
               	nopl	(%rax)
               	cmpq	%rcx, %rdx
               	jae	<addr>
               	leaq	-0x1(%rdx), %rax
               	cmpq	%r8, %rax
               	jae	<addr>
               	leaq	0x1(%rdx), %rax
               	cmpq	%r8, %rax
               	jae	<addr>
               	vmovq	-0x8(%rsi,%rdx,8), %xmm0
               	vsubsd	0x8(%rsi,%rdx,8), %xmm0, %xmm0
               	vmovsd	%xmm0, (%rdi,%rdx,8)
               	movq	%rax, %rdx
               	cmpq	%rcx, %rdx
               	jb	<addr>
               	movl	$0x1388, %eax           # imm = 0x1388
               	popq	%rbx
               	popq	%rbp
               	popq	%r14
               	addq	$0x30, %rsp
               	retq
               	leaq	0x3e8(%rdx), %rax
               	popq	%rbx
               	popq	%rbp
               	popq	%r14
               	addq	$0x30, %rsp
               	retq
               	movq	%rdx, %rax
               	popq	%rbx
               	popq	%rbp
               	popq	%r14
               	addq	$0x30, %rsp
               	retq

<signed_ends>:
               	pushq	%rbp
               	pushq	%rbx
               	cmpq	%rdx, %rsi
               	setl	%r8b
               	movzbq	%r8b, %r8
               	movq	%rdx, %rax
               	subq	%rsi, %rax
               	cmpq	$0x8, %rax
               	setae	%r9b
               	movzbq	%r9b, %r9
               	andq	%r9, %r8
               	movq	%rcx, %r9
               	subq	%rsi, %r9
               	xorl	%ebx, %ebx
               	cmpq	%rcx, %rsi
               	cmovgq	%rbx, %r9
               	cmpq	%rax, %r9
               	cmovbq	%r9, %rax
               	cmpq	$0x8, %rax
               	setae	%r9b
               	movzbq	%r9b, %r9
               	andq	%r9, %r8
               	testq	%r8, %r8
               	je	<addr>
               	andq	$-0x4, %rax
               	movq	%rax, %rbx
               	shlq	$0x3, %rbx
               	addq	%rsi, %rax
               	xorl	%r8d, %r8d
               	leaq	(%rdi,%r8), %r9
               	vmovups	(%r9), %ymm0
               	vpaddq	<rip>, %ymm0, %ymm0 # <addr>
               	vmovups	%ymm0, (%r9)
               	addq	$0x20, %r8
               	cmpq	%rbx, %r8
               	jne	<addr>
               	vzeroupper
               	nop
               	cmpq	%rdx, %rax
               	jge	<addr>
               	cmpq	%rcx, %rax
               	jge	<addr>
               	movq	%rax, %r8
               	subq	%rsi, %r8
               	addq	$0x5, (%rdi,%r8,8)
               	incq	%rax
               	cmpq	%rdx, %rax
               	jl	<addr>
               	popq	%rbx
               	popq	%rbp
               	retq
               	movq	%rsi, %rax
               	jmp	<addr>

<sum_checked>:
               	movl	$0x1, %ecx
               	xorl	%eax, %eax
               	cmpq	$0x10, %rsi
               	setae	%r8b
               	movzbq	%r8b, %r8
               	cmpq	%rsi, %rdx
               	movq	%rsi, %r9
               	cmovbq	%rdx, %r9
               	cmpq	$0x10, %r9
               	setae	%r10b
               	movzbq	%r10b, %r10
               	andq	%r10, %r8
               	testq	%r8, %r8
               	je	<addr>
               	movq	%r9, %rax
               	andq	$-0x8, %rax
               	movq	%rax, %r8
               	shlq	$0x2, %r8
               	xorl	%ecx, %ecx
               	vpxor	%xmm0, %xmm0, %xmm0
               	vpaddd	(%rdi,%rcx), %ymm0, %ymm0
               	addq	$0x20, %rcx
               	cmpq	%r8, %rcx
               	jne	<addr>
               	vmovdqa	%xmm0, %xmm1
               	vextracti128	$0x1, %ymm0, %xmm0
               	vpaddd	%xmm0, %xmm1, %xmm0
               	vpsrldq	$0x8, %xmm0, %xmm1      # xmm1 = xmm0[8,9,10,11,12,13,14,15],zero,zero,zero,zero,zero,zero,zero,zero
               	vpaddd	%xmm1, %xmm0, %xmm0
               	vpsrldq	$0x4, %xmm0, %xmm1      # xmm1 = xmm0[4,5,6,7,8,9,10,11,12,13,14,15],zero,zero,zero,zero
               	vpaddd	%xmm1, %xmm0, %xmm0
               	vmovd	%xmm0, %ecx
               	movslq	%ecx, %rcx
               	incl	%ecx
               	vzeroupper
               	cmpq	%rsi, %rax
               	jae	<addr>
               	cmpq	%rdx, %rax
               	jae	<addr>
               	addl	(%rdi,%rax,4), %ecx
               	incq	%rax
               	cmpq	%rsi, %rax
               	jb	<addr>
               	movl	%ecx, %ecx
               	shlq	$0x20, %rax
               	addq	%rcx, %rax
               	retq

<sum_words>:
               	shlq	$0x3, %rsi
               	xorl	%eax, %eax
               	shrq	$0x3, %rsi
               	xorl	%ecx, %ecx
               	cmpq	$0x8, %rsi
               	jb	<addr>
               	movq	%rsi, %rcx
               	andq	$-0x4, %rcx
               	movq	%rcx, %rdx
               	shlq	$0x3, %rdx
               	xorl	%eax, %eax
               	vpxor	%xmm0, %xmm0, %xmm0
               	vpaddq	(%rdi,%rax), %ymm0, %ymm0
               	addq	$0x20, %rax
               	cmpq	%rdx, %rax
               	jne	<addr>
               	vmovdqa	%xmm0, %xmm1
               	vextracti128	$0x1, %ymm0, %xmm0
               	vpaddq	%xmm0, %xmm1, %xmm0
               	vpsrldq	$0x8, %xmm0, %xmm1      # xmm1 = xmm0[8,9,10,11,12,13,14,15],zero,zero,zero,zero,zero,zero,zero,zero
               	vpaddq	%xmm1, %xmm0, %xmm0
               	vmovq	%xmm0, %rax
               	vzeroupper
               	movq	%rcx, %rdx
               	shlq	$0x3, %rdx
               	addq	%rdi, %rdx
               	cmpq	%rsi, %rcx
               	jae	<addr>
               	addq	(%rdx), %rax
               	incq	%rcx
               	movq	%rcx, %rdx
               	shlq	$0x3, %rdx
               	addq	%rdi, %rdx
               	cmpq	%rsi, %rcx
               	jb	<addr>
               	retq

<zipped>:
               	shlq	$0x3, %rdx
               	shlq	$0x3, %rcx
               	shrq	$0x3, %rdx
               	shrq	$0x3, %rcx
               	xorl	%eax, %eax
               	cmpq	$0x8, %rdx
               	setae	%r9b
               	movzbq	%r9b, %r9
               	cmpq	%rdx, %rcx
               	movq	%rdx, %r8
               	cmovbq	%rcx, %r8
               	cmpq	$0x8, %r8
               	setae	%r10b
               	movzbq	%r10b, %r10
               	andq	%r10, %r9
               	testq	%r9, %r9
               	je	<addr>
               	andq	$-0x8, %r8
               	movq	%r8, %r11
               	shlq	$0x3, %r11
               	leaq	(%rdi,%r11), %r9
               	leaq	(%rsi,%r11), %r10
               	cmpq	%rsi, %r9
               	setbe	%r9b
               	movzbq	%r9b, %r9
               	cmpq	%rdi, %r10
               	setbe	%r10b
               	movzbq	%r10b, %r10
               	orq	%r10, %r9
               	testq	%r9, %r9
               	je	<addr>
               	xorl	%eax, %eax
               	leaq	(%rdi,%rax), %r9
               	vmovups	(%r9), %ymm0
               	vmovups	0x20(%r9), %ymm1
               	leaq	(%rsi,%rax), %r10
               	vaddpd	(%r10), %ymm0, %ymm0
               	vaddpd	0x20(%r10), %ymm1, %ymm1
               	vmovups	%ymm0, (%r9)
               	vmovups	%ymm1, 0x20(%r9)
               	addq	$0x40, %rax
               	cmpq	%r11, %rax
               	jne	<addr>
               	vzeroupper
               	movq	%r8, %rax
               	movq	%rax, %r9
               	shlq	$0x3, %r9
               	leaq	(%rdi,%r9), %r8
               	addq	%rsi, %r9
               	cmpq	%rdx, %rax
               	jae	<addr>
               	cmpq	%rcx, %rax
               	jae	<addr>
               	vmovsd	(%r8), %xmm0
               	vaddsd	(%r9), %xmm0, %xmm0
               	vmovsd	%xmm0, (%r8)
               	incq	%rax
               	movq	%rax, %r9
               	shlq	$0x3, %r9
               	leaq	(%rdi,%r9), %r8
               	addq	%rsi, %r9
               	cmpq	%rdx, %rax
               	jb	<addr>
               	movq	%r8, %rax
               	subq	%rdi, %rax
               	sarq	$0x3, %rax
               	retq

<to_fixed_end>:
               	xorl	%eax, %eax
               	vmovsd	<rip>, %xmm0 # <addr>
               	vbroadcastsd	%xmm0, %ymm0
               	leaq	(%rdi,%rax), %rcx
               	vaddpd	(%rcx), %ymm0, %ymm1
               	vaddpd	0x20(%rcx), %ymm0, %ymm2
               	vmovups	%ymm1, (%rcx)
               	vmovups	%ymm2, 0x20(%rcx)
               	addq	$0x40, %rax
               	cmpq	$0x180, %rax            # imm = 0x180
               	jne	<addr>
               	vzeroupper
               	leaq	0x180(%rdi), %rax
               	retq

<main>:
               	subq	$0x18, %rsp
               	pushq	%r15
               	pushq	%r14
               	pushq	%r13
               	pushq	%r12
               	pushq	%rbp
               	pushq	%rbx
               	xorl	%r12d, %r12d
               	jmp	<addr>
               	incq	%r12
               	nopw	%cs:(%rax,%rax)
               	cmpl	$0x100, %r12d           # imm = 0x100
               	jge	<addr>
               	leaq	<rip>, %rax # <addr>
               	movq	%r12, %rcx
               	shrq	$0x4, %rcx
               	movq	(%rax,%rcx,8), %rbx
               	movq	%r12, %rcx
               	andq	$0xf, %rcx
               	movq	(%rax,%rcx,8), %rbp
               	cmpq	%rbp, %rbx
               	movq	%rbp, %r14
               	cmovbq	%rbx, %r14
               	xorl	%eax, %eax
               	leaq	<rip>, %rcx # <addr>
               	leaq	<rip>, %rdx # <addr>
               	vxorps	%xmm0, %xmm0, %xmm0
               	vcvtsi2sd	%rax, %xmm0, %xmm0
               	vmulsd	<rip>, %xmm0, %xmm0 # <addr>
               	vmovsd	%xmm0, (%rdx,%rax,8)
               	vmovsd	%xmm0, (%rcx,%rax,8)
               	leaq	<rip>, %rdx # <addr>
               	movl	$0x64, %ecx
               	subq	%rax, %rcx
               	vxorps	%xmm0, %xmm0, %xmm0
               	vcvtsi2sd	%rcx, %xmm0, %xmm0
               	vmovsd	%xmm0, (%rdx,%rax,8)
               	leaq	<rip>, %rdx # <addr>
               	leaq	<rip>, %rsi # <addr>
               	leaq	(%rax,%rax,2), %rcx
               	movq	%rcx, (%rsi,%rax,8)
               	movq	%rcx, (%rdx,%rax,8)
               	leaq	<rip>, %rcx # <addr>
               	imull	$0x4d, %eax, %edx
               	addl	$0xf0000000, %edx       # imm = 0xF0000000
               	movl	%edx, (%rcx,%rax,4)
               	incq	%rax
               	cmpl	$0x50, %eax
               	jl	<addr>
               	xorl	%eax, %eax
               	nopw	(%rax,%rax)
               	cmpq	$0x8, %r14
               	jb	<addr>
               	movq	%r14, %rax
               	andq	$-0x8, %rax
               	movq	%rax, %rdi
               	shlq	$0x3, %rdi
               	leaq	<rip>, %r8 # <addr>
               	leaq	<rip>, %r9 # <addr>
               	xorl	%ecx, %ecx
               	leaq	(%r8,%rcx), %rdx
               	vmovups	(%rdx), %ymm0
               	vmovups	0x20(%rdx), %ymm1
               	leaq	(%r9,%rcx), %rsi
               	vaddpd	(%rsi), %ymm0, %ymm0
               	vaddpd	0x20(%rsi), %ymm1, %ymm1
               	vmovups	%ymm0, (%rdx)
               	vmovups	%ymm1, 0x20(%rdx)
               	addq	$0x40, %rcx
               	cmpq	%rdi, %rcx
               	jne	<addr>
               	vzeroupper
               	cmpq	%r14, %rax
               	jae	<addr>
               	leaq	<rip>, %rcx # <addr>
               	vmovq	(%rcx,%rax,8), %xmm0
               	leaq	<rip>, %rdx # <addr>
               	vaddsd	(%rdx,%rax,8), %xmm0, %xmm0
               	vmovsd	%xmm0, (%rcx,%rax,8)
               	incq	%rax
               	cmpq	%r14, %rax
               	jb	<addr>
               	movq	%rbx, %rdx
               	movq	%rbp, %rcx
               	leaq	<rip>, %rdi # <addr>
               	leaq	<rip>, %rsi # <addr>
               	callq	<addr>
               	movq	%rax, %r15
               	cmpq	%r14, %r15
               	jne	<addr>
               	leaq	<rip>, %rdi # <addr>
               	leaq	<rip>, %rsi # <addr>
               	movl	$0x280, %edx            # imm = 0x280
               	callq	<addr>
               	movslq	%eax, %rax
               	testq	%rax, %rax
               	jne	<addr>
               	leaq	<rip>, %rdi # <addr>
               	leaq	<rip>, %rsi # <addr>
               	movl	$0x280, %edx            # imm = 0x280
               	callq	<addr>
               	movslq	%eax, %rax
               	testq	%rax, %rax
               	jne	<addr>
               	xorl	%eax, %eax
               	nopw	(%rax,%rax)
               	cmpq	$0x8, %r14
               	jb	<addr>
               	movq	%r14, %rax
               	andq	$-0x8, %rax
               	movq	%rax, %rdi
               	shlq	$0x3, %rdi
               	leaq	<rip>, %r8 # <addr>
               	leaq	<rip>, %r9 # <addr>
               	xorl	%ecx, %ecx
               	leaq	(%r8,%rcx), %rdx
               	vmovups	(%rdx), %ymm0
               	vmovups	0x20(%rdx), %ymm1
               	leaq	(%r9,%rcx), %rsi
               	vaddpd	(%rsi), %ymm0, %ymm0
               	vaddpd	0x20(%rsi), %ymm1, %ymm1
               	vmovups	%ymm0, (%rdx)
               	vmovups	%ymm1, 0x20(%rdx)
               	addq	$0x40, %rcx
               	cmpq	%rdi, %rcx
               	jne	<addr>
               	vzeroupper
               	cmpq	%r14, %rax
               	jae	<addr>
               	leaq	<rip>, %rcx # <addr>
               	vmovq	(%rcx,%rax,8), %xmm0
               	leaq	<rip>, %rdx # <addr>
               	vaddsd	(%rdx,%rax,8), %xmm0, %xmm0
               	vmovsd	%xmm0, (%rcx,%rax,8)
               	incq	%rax
               	cmpq	%r14, %rax
               	jb	<addr>
               	movq	%rbx, %rdx
               	movq	%rbp, %rcx
               	leaq	<rip>, %rdi # <addr>
               	leaq	<rip>, %rsi # <addr>
               	callq	<addr>
               	movq	%rax, %r15
               	cmpq	%r14, %r15
               	jne	<addr>
               	leaq	<rip>, %rdi # <addr>
               	leaq	<rip>, %rsi # <addr>
               	movl	$0x280, %edx            # imm = 0x280
               	callq	<addr>
               	movslq	%eax, %rax
               	testq	%rax, %rax
               	jne	<addr>
               	leaq	<rip>, %rdi # <addr>
               	leaq	<rip>, %rsi # <addr>
               	movl	$0x280, %edx            # imm = 0x280
               	callq	<addr>
               	movslq	%eax, %rax
               	testq	%rax, %rax
               	jne	<addr>
               	xorl	%eax, %eax
               	cmpq	$0x8, %rbx
               	setae	%dl
               	movzbq	%dl, %rdx
               	leaq	0x1(%rbp), %rcx
               	xorl	%esi, %esi
               	cmpq	$-0x1, %rbp
               	cmovbq	%rsi, %rcx
               	cmpq	%rbx, %rcx
               	cmovaeq	%rbx, %rcx
               	cmpq	$0x8, %rcx
               	setae	%sil
               	movzbq	%sil, %rsi
               	andq	%rsi, %rdx
               	testq	%rdx, %rdx
               	je	<addr>
               	movq	%rcx, %rax
               	andq	$-0x8, %rax
               	movq	%rax, %rsi
               	shlq	$0x3, %rsi
               	leaq	<rip>, %rdi # <addr>
               	xorl	%ecx, %ecx
               	vmovsd	<rip>, %xmm0 # <addr>
               	vbroadcastsd	%xmm0, %ymm0
               	leaq	(%rdi,%rcx), %rdx
               	vmulpd	(%rdx), %ymm0, %ymm1
               	vmulpd	0x20(%rdx), %ymm0, %ymm2
               	vmovups	%ymm1, (%rdx)
               	vmovups	%ymm2, 0x20(%rdx)
               	addq	$0x40, %rcx
               	cmpq	%rsi, %rcx
               	jne	<addr>
               	vzeroupper
               	cmpq	%rbx, %rax
               	jae	<addr>
               	cmpq	%rbp, %rax
               	ja	<addr>
               	leaq	<rip>, %rcx # <addr>
               	vmovq	(%rcx,%rax,8), %xmm0
               	vmulsd	<rip>, %xmm0, %xmm0 # <addr>
               	vmovsd	%xmm0, (%rcx,%rax,8)
               	incq	%rax
               	nopl	(%rax,%rax)
               	cmpq	%rbx, %rax
               	jb	<addr>
               	movq	%rbx, %rsi
               	movq	%rbp, %rdx
               	leaq	<rip>, %rdi # <addr>
               	callq	<addr>
               	movq	%rax, %r15
               	nopw	(%rax,%rax)
               	cmpq	%r14, %r15
               	jne	<addr>
               	leaq	<rip>, %rdi # <addr>
               	leaq	<rip>, %rsi # <addr>
               	movl	$0x280, %edx            # imm = 0x280
               	callq	<addr>
               	movslq	%eax, %rax
               	testq	%rax, %rax
               	jne	<addr>
               	leaq	<rip>, %rdi # <addr>
               	leaq	<rip>, %rsi # <addr>
               	movl	$0x280, %edx            # imm = 0x280
               	callq	<addr>
               	movslq	%eax, %rax
               	testq	%rax, %rax
               	jne	<addr>
               	movl	$0x1388, %r15d          # imm = 0x1388
               	movl	$0x1, %eax
               	cmpq	$0x1, %rbx
               	seta	%dl
               	movzbq	%dl, %rdx
               	leaq	-0x1(%rbx), %rcx
               	cmpq	$0x8, %rcx
               	setae	%sil
               	movzbq	%sil, %rsi
               	andq	%rsi, %rdx
               	cmpq	%rcx, %rbp
               	cmovbq	%rbp, %rcx
               	leaq	-0x2(%rbp), %rsi
               	xorl	%edi, %edi
               	cmpq	$0x2, %rbp
               	cmovbq	%rdi, %rsi
               	cmpq	%rcx, %rsi
               	cmovbq	%rsi, %rcx
               	cmpq	$0x8, %rcx
               	setae	%sil
               	movzbq	%sil, %rsi
               	andq	%rsi, %rdx
               	testq	%rdx, %rdx
               	je	<addr>
               	andq	$-0x8, %rcx
               	movq	%rcx, %rsi
               	shlq	$0x3, %rsi
               	leaq	<rip>, %rax # <addr>
               	addq	$0x8, %rax
               	leaq	-0x8(%rax), %rdi
               	leaq	<rip>, %rax # <addr>
               	leaq	0x8(%rax), %r8
               	leaq	0x1(%rcx), %rax
               	xorl	%ecx, %ecx
               	leaq	(%rdi,%rcx), %rdx
               	vmovups	(%rdx), %ymm0
               	vmovups	0x20(%rdx), %ymm1
               	vsubpd	0x10(%rdx), %ymm0, %ymm0
               	vsubpd	0x30(%rdx), %ymm1, %ymm1
               	leaq	(%r8,%rcx), %rdx
               	vmovups	%ymm0, (%rdx)
               	vmovups	%ymm1, 0x20(%rdx)
               	addq	$0x40, %rcx
               	cmpq	%rsi, %rcx
               	jne	<addr>
               	vzeroupper
               	cmpq	%rbx, %rax
               	jae	<addr>
               	leaq	-0x1(%rax), %rcx
               	cmpq	%rbp, %rcx
               	jae	<addr>
               	leaq	0x1(%rax), %rcx
               	cmpq	%rbp, %rcx
               	jae	<addr>
               	leaq	<rip>, %rsi # <addr>
               	leaq	<rip>, %rdx # <addr>
               	vmovq	-0x8(%rdx,%rax,8), %xmm0
               	vsubsd	0x8(%rdx,%rax,8), %xmm0, %xmm0
               	vmovsd	%xmm0, (%rsi,%rax,8)
               	movq	%rcx, %rax
               	cmpq	%rbx, %rax
               	jb	<addr>
               	movq	%rbx, %rcx
               	movq	%rbp, %r8
               	leaq	<rip>, %rdi # <addr>
               	leaq	<rip>, %rsi # <addr>
               	movl	$0x1, %edx
               	callq	<addr>
               	movq	%rax, %r13
               	cmpq	%r15, %r13
               	jne	<addr>
               	leaq	<rip>, %rdi # <addr>
               	leaq	<rip>, %rsi # <addr>
               	movl	$0x280, %edx            # imm = 0x280
               	callq	<addr>
               	movslq	%eax, %rax
               	nopl	(%rax,%rax)
               	testq	%rax, %rax
               	jne	<addr>
               	leaq	<rip>, %rdi # <addr>
               	leaq	<rip>, %rsi # <addr>
               	movl	$0x280, %edx            # imm = 0x280
               	callq	<addr>
               	movslq	%eax, %rax
               	testq	%rax, %rax
               	jne	<addr>
               	movq	%rbx, %rcx
               	movq	%rbp, %r8
               	leaq	<rip>, %rdi # <addr>
               	leaq	<rip>, %rsi # <addr>
               	xorl	%edx, %edx
               	callq	<addr>
               	movq	%rax, %r15
               	xorl	%r13d, %r13d
               	movl	$0x1388, %eax           # imm = 0x1388
               	testq	%rbx, %rbx
               	cmoveq	%rax, %r13
               	cmpq	%r13, %r15
               	jne	<addr>
               	leaq	<rip>, %rdi # <addr>
               	leaq	<rip>, %rsi # <addr>
               	movl	$0x280, %edx            # imm = 0x280
               	callq	<addr>
               	movslq	%eax, %rax
               	testq	%rax, %rax
               	jne	<addr>
               	leaq	<rip>, %rdi # <addr>
               	leaq	<rip>, %rsi # <addr>
               	movl	$0x280, %edx            # imm = 0x280
               	callq	<addr>
               	movslq	%eax, %rax
               	testq	%rax, %rax
               	jne	<addr>
               	movq	%rbx, %rsi
               	shrq	%rsi
               	movq	%rsi, %r15
               	negq	%r15
               	movq	%r14, %r13
               	shrq	%r13
               	cmpq	%r13, %r15
               	setl	%cl
               	movzbq	%cl, %rcx
               	leaq	(%r13,%rsi), %rax
               	cmpq	$0x8, %rax
               	setae	%dl
               	movzbq	%dl, %rdx
               	andq	%rdx, %rcx
               	testq	%rcx, %rcx
               	je	<addr>
               	andq	$-0x4, %rax
               	movq	%rax, %rdi
               	shlq	$0x3, %rdi
               	movq	%r15, %rcx
               	shlq	$0x3, %rcx
               	leaq	<rip>, %rdx # <addr>
               	movq	%rsi, %r8
               	shlq	$0x3, %r8
               	addq	%r8, %rdx
               	leaq	(%rdx,%rcx), %r8
               	subq	%rsi, %rax
               	xorl	%ecx, %ecx
               	leaq	(%r8,%rcx), %rdx
               	vmovups	(%rdx), %ymm0
               	vpaddq	<rip>, %ymm0, %ymm0 # <addr>
               	vmovups	%ymm0, (%rdx)
               	addq	$0x20, %rcx
               	cmpq	%rdi, %rcx
               	jne	<addr>
               	vzeroupper
               	cmpq	%r13, %rax
               	jge	<addr>
               	leaq	<rip>, %rcx # <addr>
               	leaq	(%rax,%rsi), %rdx
               	addq	$0x5, (%rcx,%rdx,8)
               	incq	%rax
               	cmpq	%r13, %rax
               	jl	<addr>
               	movq	%rbx, %rdx
               	shrq	%rdx
               	movq	%rbp, %rcx
               	shrq	%rcx
               	movq	%r15, %rsi
               	leaq	<rip>, %rdi # <addr>
               	callq	<addr>
               	movq	%rax, %rcx
               	cmpq	%r13, %r15
               	cmovlq	%r13, %r15
               	cmpq	%r15, %rcx
               	jne	<addr>
               	movq	%rcx, 0x38(%rsp)
               	leaq	<rip>, %rdi # <addr>
               	leaq	<rip>, %rsi # <addr>
               	movl	$0x280, %edx            # imm = 0x280
               	callq	<addr>
               	movslq	%eax, %rax
               	movq	0x38(%rsp), %rcx
               	testq	%rax, %rax
               	jne	<addr>
               	movq	%rcx, 0x38(%rsp)
               	leaq	<rip>, %rdi # <addr>
               	leaq	<rip>, %rsi # <addr>
               	movl	$0x280, %edx            # imm = 0x280
               	callq	<addr>
               	movslq	%eax, %rax
               	movq	0x38(%rsp), %rcx
               	testq	%rax, %rax
               	jne	<addr>
               	movq	%rbx, %rdx
               	leaq	<rip>, %rdi # <addr>
               	movl	$0x3, %esi
               	movabsq	$-0x8000000000000000, %rcx # imm = 0x8000000000000000
               	callq	<addr>
               	movq	%rax, %r15
               	cmpq	$0x3, %r15
               	jne	<addr>
               	leaq	<rip>, %rdi # <addr>
               	leaq	<rip>, %rsi # <addr>
               	movl	$0x280, %edx            # imm = 0x280
               	callq	<addr>
               	movslq	%eax, %rax
               	testq	%rax, %rax
               	jne	<addr>
               	leaq	<rip>, %rdi # <addr>
               	leaq	<rip>, %rsi # <addr>
               	movl	$0x280, %edx            # imm = 0x280
               	callq	<addr>
               	movslq	%eax, %rax
               	testq	%rax, %rax
               	jne	<addr>
               	movl	$0x1, %r15d
               	xorl	%eax, %eax
               	cmpq	$0x10, %r14
               	jb	<addr>
               	movq	%r14, %rax
               	andq	$-0x8, %rax
               	movq	%rax, %rdx
               	shlq	$0x2, %rdx
               	leaq	<rip>, %rsi # <addr>
               	xorl	%ecx, %ecx
               	vpxor	%xmm0, %xmm0, %xmm0
               	vpaddd	(%rsi,%rcx), %ymm0, %ymm0
               	addq	$0x20, %rcx
               	cmpq	%rdx, %rcx
               	jne	<addr>
               	vmovdqa	%xmm0, %xmm1
               	vextracti128	$0x1, %ymm0, %xmm0
               	vpaddd	%xmm0, %xmm1, %xmm0
               	vpsrldq	$0x8, %xmm0, %xmm1      # xmm1 = xmm0[8,9,10,11,12,13,14,15],zero,zero,zero,zero,zero,zero,zero,zero
               	vpaddd	%xmm1, %xmm0, %xmm0
               	vpsrldq	$0x4, %xmm0, %xmm1      # xmm1 = xmm0[4,5,6,7,8,9,10,11,12,13,14,15],zero,zero,zero,zero
               	vpaddd	%xmm1, %xmm0, %xmm0
               	vmovd	%xmm0, %ecx
               	movslq	%ecx, %rcx
               	leal	0x1(%rcx), %r15d
               	vzeroupper
               	cmpq	%r14, %rax
               	jae	<addr>
               	leaq	<rip>, %rcx # <addr>
               	addl	(%rcx,%rax,4), %r15d
               	incq	%rax
               	cmpq	%r14, %rax
               	jb	<addr>
               	movq	%rbx, %rsi
               	movq	%rbp, %rdx
               	leaq	<rip>, %rdi # <addr>
               	callq	<addr>
               	movq	%rax, %r13
               	movl	%r15d, %eax
               	movq	%r14, %rcx
               	shlq	$0x20, %rcx
               	leaq	(%rax,%rcx), %r14
               	cmpq	%r14, %r13
               	jne	<addr>
               	leaq	<rip>, %rdi # <addr>
               	leaq	<rip>, %rsi # <addr>
               	movl	$0x280, %edx            # imm = 0x280
               	callq	<addr>
               	movslq	%eax, %rax
               	testq	%rax, %rax
               	jne	<addr>
               	leaq	<rip>, %rdi # <addr>
               	leaq	<rip>, %rsi # <addr>
               	movl	$0x280, %edx            # imm = 0x280
               	callq	<addr>
               	movslq	%eax, %rax
               	testq	%rax, %rax
               	jne	<addr>
               	xorl	%eax, %eax
               	nopw	(%rax,%rax)
               	cmpq	$0x8, %rbx
               	jb	<addr>
               	movq	%rbx, %rax
               	andq	$-0x4, %rax
               	movq	%rax, %rdx
               	shlq	$0x3, %rdx
               	leaq	<rip>, %rsi # <addr>
               	xorl	%ecx, %ecx
               	vpxor	%xmm0, %xmm0, %xmm0
               	vpaddq	(%rsi,%rcx), %ymm0, %ymm0
               	addq	$0x20, %rcx
               	cmpq	%rdx, %rcx
               	jne	<addr>
               	vmovdqa	%xmm0, %xmm1
               	vextracti128	$0x1, %ymm0, %xmm0
               	vpaddq	%xmm0, %xmm1, %xmm0
               	vpsrldq	$0x8, %xmm0, %xmm1      # xmm1 = xmm0[8,9,10,11,12,13,14,15],zero,zero,zero,zero,zero,zero,zero,zero
               	vpaddq	%xmm1, %xmm0, %xmm0
               	vmovq	%xmm0, %rbp
               	vzeroupper
               	cmpq	%rbx, %rax
               	jae	<addr>
               	leaq	<rip>, %rcx # <addr>
               	addq	(%rcx,%rax,8), %rbp
               	incq	%rax
               	cmpq	%rbx, %rax
               	jb	<addr>
               	movq	%rbx, %rsi
               	leaq	<rip>, %rdi # <addr>
               	callq	<addr>
               	movq	%rax, %r14
               	cmpq	%rbp, %r14
               	jne	<addr>
               	leaq	<rip>, %rdi # <addr>
               	leaq	<rip>, %rsi # <addr>
               	movl	$0x280, %edx            # imm = 0x280
               	callq	<addr>
               	movslq	%eax, %rax
               	testq	%rax, %rax
               	jne	<addr>
               	leaq	<rip>, %rdi # <addr>
               	leaq	<rip>, %rsi # <addr>
               	movl	$0x280, %edx            # imm = 0x280
               	callq	<addr>
               	movslq	%eax, %rax
               	testq	%rax, %rax
               	jne	<addr>
               	movabsq	$-0x6000000000000000, %rsi # imm = 0xA000000000000000
               	addq	%rbx, %rsi
               	leaq	<rip>, %rdi # <addr>
               	callq	<addr>
               	movq	%rax, %r14
               	cmpq	%rbp, %r14
               	jne	<addr>
               	leaq	<rip>, %rdi # <addr>
               	leaq	<rip>, %rsi # <addr>
               	movl	$0x280, %edx            # imm = 0x280
               	callq	<addr>
               	movslq	%eax, %rax
               	testq	%rax, %rax
               	jne	<addr>
               	leaq	<rip>, %rdi # <addr>
               	leaq	<rip>, %rsi # <addr>
               	movl	$0x280, %edx            # imm = 0x280
               	callq	<addr>
               	movslq	%eax, %rax
               	testq	%rax, %rax
               	je	<addr>
               	movq	%rbx, %rdx
               	movq	%rbp, %r9
               	movq	%r14, %r8
               	leaq	<rip>, %rdi # <addr>
               	leaq	<rip>, %rsi # <addr>
               	movl	$0x1, %ecx
               	movb	$0x0, %al
               	callq	<addr>
               	addl	$0x1, <rip> # <addr>
               	jmp	<addr>
               	movq	%rbx, %rdx
               	movq	%rbp, %r9
               	movq	%r14, %r8
               	leaq	<rip>, %rdi # <addr>
               	leaq	<rip>, %rsi # <addr>
               	xorl	%ecx, %ecx
               	movb	$0x0, %al
               	callq	<addr>
               	addl	$0x1, <rip> # <addr>
               	jmp	<addr>
               	movq	%rax, %rbp
               	jmp	<addr>
               	movq	%rbx, %rdx
               	movq	%r14, %r9
               	movq	%r13, %r8
               	movq	%rbp, %rcx
               	leaq	<rip>, %rdi # <addr>
               	leaq	<rip>, %rsi # <addr>
               	movb	$0x0, %al
               	callq	<addr>
               	addl	$0x1, <rip> # <addr>
               	jmp	<addr>
               	movq	%rbx, %rdx
               	movq	%r15, %r8
               	movq	%rbp, %rcx
               	leaq	<rip>, %rdi # <addr>
               	leaq	<rip>, %rsi # <addr>
               	movl	$0x3, %r9d
               	movb	$0x0, %al
               	callq	<addr>
               	addl	$0x1, <rip> # <addr>
               	jmp	<addr>
               	movq	%rbx, %rdx
               	movq	%r15, %r9
               	movq	%rcx, %r8
               	movq	%rbp, %rcx
               	leaq	<rip>, %rdi # <addr>
               	leaq	<rip>, %rsi # <addr>
               	movb	$0x0, %al
               	callq	<addr>
               	addl	$0x1, <rip> # <addr>
               	jmp	<addr>
               	movq	%r15, %rax
               	jmp	<addr>
               	movq	%rbx, %rdx
               	movq	%r13, %r9
               	movq	%r15, %r8
               	movq	%rbp, %rcx
               	leaq	<rip>, %rdi # <addr>
               	leaq	<rip>, %rsi # <addr>
               	movb	$0x0, %al
               	callq	<addr>
               	addl	$0x1, <rip> # <addr>
               	jmp	<addr>
               	movq	%rbx, %rdx
               	movq	%r15, %r9
               	movq	%r13, %r8
               	movq	%rbp, %rcx
               	leaq	<rip>, %rdi # <addr>
               	leaq	<rip>, %rsi # <addr>
               	movb	$0x0, %al
               	callq	<addr>
               	addl	$0x1, <rip> # <addr>
               	jmp	<addr>
               	leaq	%cs:-0x1(%rax), %rcx
               	leaq	%cs:0x3e8(%rax), %r15
               	cmpq	%rbp, %rcx
               	cmovaeq	%rax, %r15
               	jmp	<addr>
               	movq	%rbx, %rdx
               	movq	%r14, %r9
               	movq	%r15, %r8
               	movq	%rbp, %rcx
               	leaq	<rip>, %rdi # <addr>
               	leaq	<rip>, %rsi # <addr>
               	movb	$0x0, %al
               	callq	<addr>
               	addl	$0x1, <rip> # <addr>
               	jmp	<addr>
               	movq	%rbx, %rdx
               	movq	%r14, %r9
               	movq	%r15, %r8
               	movq	%rbp, %rcx
               	leaq	<rip>, %rdi # <addr>
               	leaq	<rip>, %rsi # <addr>
               	movb	$0x0, %al
               	callq	<addr>
               	addl	$0x1, <rip> # <addr>
               	jmp	<addr>
               	movq	%rbx, %rdx
               	movq	%r14, %r9
               	movq	%r15, %r8
               	movq	%rbp, %rcx
               	leaq	<rip>, %rdi # <addr>
               	leaq	<rip>, %rsi # <addr>
               	movb	$0x0, %al
               	callq	<addr>
               	addl	$0x1, <rip> # <addr>
               	jmp	<addr>
               	leaq	<rip>, %rdx # <addr>
               	leaq	<rip>, %rsi # <addr>
               	leaq	<rip>, %rdi # <addr>
               	leaq	<rip>, %r8 # <addr>
               	leaq	<rip>, %r9 # <addr>
               	leaq	<rip>, %r10 # <addr>
               	xorl	%eax, %eax
               	vxorps	%xmm0, %xmm0, %xmm0
               	vcvtsi2sd	%rax, %xmm0, %xmm0
               	vmulsd	<rip>, %xmm0, %xmm0 # <addr>
               	vmovsd	%xmm0, (%rdi,%rax,8)
               	vmovsd	%xmm0, (%rdx,%rax,8)
               	movl	$0x64, %ecx
               	subq	%rax, %rcx
               	vxorps	%xmm0, %xmm0, %xmm0
               	vcvtsi2sd	%rcx, %xmm0, %xmm0
               	vmovsd	%xmm0, (%rsi,%rax,8)
               	leaq	(%rax,%rax,2), %rcx
               	movq	%rcx, (%r9,%rax,8)
               	movq	%rcx, (%r8,%rax,8)
               	imull	$0x4d, %eax, %ecx
               	addl	$0xf0000000, %ecx       # imm = 0xF0000000
               	movl	%ecx, (%r10,%rax,4)
               	incq	%rax
               	cmpl	$0x50, %eax
               	jl	<addr>
               	leaq	<rip>, %rdx # <addr>
               	xorl	%eax, %eax
               	vmovsd	<rip>, %xmm0 # <addr>
               	vbroadcastsd	%xmm0, %ymm0
               	leaq	(%rdx,%rax), %rcx
               	vaddpd	(%rcx), %ymm0, %ymm1
               	vaddpd	0x20(%rcx), %ymm0, %ymm2
               	vmovups	%ymm1, (%rcx)
               	vmovups	%ymm2, 0x20(%rcx)
               	addq	$0x40, %rax
               	cmpq	$0x180, %rax            # imm = 0x180
               	jne	<addr>
               	vzeroupper
               	leaq	<rip>, %rdi # <addr>
               	callq	<addr>
               	leaq	<rip>, %rdi # <addr>
               	subq	%rdi, %rax
               	movq	%rax, %rbx
               	sarq	$0x3, %rbx
               	cmpq	$0x30, %rbx
               	jne	<addr>
               	leaq	<rip>, %rsi # <addr>
               	movl	$0x280, %edx            # imm = 0x280
               	callq	<addr>
               	movslq	%eax, %rax
               	testq	%rax, %rax
               	jne	<addr>
               	leaq	<rip>, %rdi # <addr>
               	leaq	<rip>, %rsi # <addr>
               	movl	$0x280, %edx            # imm = 0x280
               	callq	<addr>
               	movslq	%eax, %rax
               	testq	%rax, %rax
               	jne	<addr>
               	cmpl	$0x0, <rip> # <addr>
               	setne	%al
               	movzbq	%al, %rax
               	popq	%rbx
               	popq	%rbp
               	popq	%r12
               	popq	%r13
               	popq	%r14
               	popq	%r15
               	addq	$0x18, %rsp
               	retq
               	movq	%rbx, %r8
               	leaq	<rip>, %rdi # <addr>
               	leaq	<rip>, %rsi # <addr>
               	xorl	%edx, %edx
               	xorl	%ecx, %ecx
               	movl	$0x30, %r9d
               	movb	$0x0, %al
               	callq	<addr>
               	addl	$0x1, <rip> # <addr>
               	jmp	<addr>
