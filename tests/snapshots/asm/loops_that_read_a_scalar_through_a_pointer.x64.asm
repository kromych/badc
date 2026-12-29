
loops_that_read_a_scalar_through_a_pointer.x64:	file format elf64-x86-64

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

<scaled>:
               	xorl	%eax, %eax
               	movl	$0x18, %r9d
               	leaq	0xc0(%rdi), %rcx
               	leaq	0xc0(%rsi), %r8
               	cmpq	%rsi, %rcx
               	setbe	%cl
               	movzbq	%cl, %rcx
               	cmpq	%rdi, %r8
               	setbe	%r8b
               	movzbq	%r8b, %r8
               	orq	%r8, %rcx
               	leaq	0xc0(%rdi), %r8
               	leaq	0x8(%rdx), %r10
               	cmpq	%rdx, %r8
               	setbe	%r8b
               	movzbq	%r8b, %r8
               	cmpq	%rdi, %r10
               	setbe	%r10b
               	movzbq	%r10b, %r10
               	orq	%r10, %r8
               	andq	%r8, %rcx
               	testq	%rcx, %rcx
               	je	<addr>
               	xorl	%eax, %eax
               	movsd	(%rdx), %xmm0
               	vbroadcastsd	%xmm0, %ymm0
               	leaq	(%rdi,%rax), %rcx
               	vmovups	(%rcx), %ymm1
               	vmovups	0x20(%rcx), %ymm2
               	leaq	(%rsi,%rax), %r8
               	vmovups	0x20(%r8), %ymm4
               	vfmadd231pd	(%r8), %ymm0, %ymm1 # ymm1 = (ymm0 * mem) + ymm1
               	vfmadd231pd	%ymm0, %ymm4, %ymm2 # ymm2 = (ymm4 * ymm0) + ymm2
               	vmovups	%ymm1, (%rcx)
               	vmovups	%ymm2, 0x20(%rcx)
               	addq	$0x40, %rax
               	cmpq	$0xc0, %rax
               	jne	<addr>
               	vzeroupper
               	movq	%r9, %rax
               	jmp	<addr>
               	vmovq	(%rdi,%rax,8), %xmm0
               	vmovq	(%rsi,%rax,8), %xmm1
               	vfmadd231sd	(%rdx), %xmm1, %xmm0 # xmm0 = (xmm1 * mem) + xmm0
               	vmovsd	%xmm0, (%rdi,%rax,8)
               	incq	%rax
               	cmpl	$0x18, %eax
               	jb	<addr>
               	retq

<raised>:
               	xorl	%eax, %eax
               	movl	$0x18, %r8d
               	leaq	0x60(%rdi), %rcx
               	leaq	0x4(%rsi), %r9
               	cmpq	%rsi, %rcx
               	setbe	%cl
               	movzbq	%cl, %rcx
               	cmpq	%rdi, %r9
               	setbe	%r9b
               	movzbq	%r9b, %r9
               	orq	%r9, %rcx
               	leaq	0x60(%rdi), %r9
               	leaq	0x4(%rdx), %r10
               	cmpq	%rdx, %r9
               	setbe	%r9b
               	movzbq	%r9b, %r9
               	cmpq	%rdi, %r10
               	setbe	%r10b
               	movzbq	%r10b, %r10
               	orq	%r10, %r9
               	andq	%r9, %rcx
               	testq	%rcx, %rcx
               	je	<addr>
               	xorl	%eax, %eax
               	movl	(%rsi), %ecx
               	vmovd	%ecx, %xmm0
               	vpbroadcastd	%xmm0, %ymm0
               	movl	(%rdx), %ecx
               	vmovd	%ecx, %xmm1
               	vpbroadcastd	%xmm1, %ymm1
               	leaq	(%rdi,%rax), %rcx
               	vmovups	(%rcx), %ymm2
               	vpmulld	<rip>, %ymm2, %ymm2
               	vpaddd	%ymm0, %ymm2, %ymm2
               	vpsubd	%ymm1, %ymm2, %ymm2
               	vmovups	%ymm2, (%rcx)
               	addq	$0x20, %rax
               	cmpq	$0x60, %rax
               	jne	<addr>
               	vzeroupper
               	movq	%r8, %rax
               	movl	(%rdi,%rax,4), %ecx
               	leal	(%rcx,%rcx,2), %ecx
               	addl	(%rsi), %ecx
               	subl	(%rdx), %ecx
               	movl	%ecx, (%rdi,%rax,4)
               	incq	%rax
               	cmpl	$0x1e, %eax
               	jb	<addr>
               	retq

<stepped>:
               	xorl	%eax, %eax
               	movl	$0x10, %edx
               	movq	0x8(%rdi), %rsi
               	leaq	0x40(%rsi), %rcx
               	leaq	0x8(%rdi), %r8
               	leaq	0x10(%rdi), %r9
               	cmpq	%r8, %rcx
               	setbe	%cl
               	movzbq	%cl, %rcx
               	cmpq	%rsi, %r9
               	setbe	%r8b
               	movzbq	%r8b, %r8
               	orq	%r8, %rcx
               	leaq	0x40(%rsi), %r8
               	leaq	0x10(%rdi), %r9
               	leaq	0x14(%rdi), %r10
               	cmpq	%r9, %r8
               	setbe	%r8b
               	movzbq	%r8b, %r8
               	cmpq	%rsi, %r10
               	setbe	%r9b
               	movzbq	%r9b, %r9
               	orq	%r9, %r8
               	andq	%r8, %rcx
               	testq	%rcx, %rcx
               	je	<addr>
               	xorl	%eax, %eax
               	movl	%cs:0x10(%rdi), %ecx
               	vmovd	%ecx, %xmm0
               	vpbroadcastd	%xmm0, %ymm0
               	leaq	(%rsi,%rax), %rcx
               	vpaddd	(%rcx), %ymm0, %ymm1
               	vmovups	%ymm1, (%rcx)
               	addq	$0x20, %rax
               	cmpq	$0x40, %rax
               	jne	<addr>
               	vzeroupper
               	movq	%rdx, %rax
               	movq	0x8(%rdi), %rcx
               	movl	(%rcx,%rax,4), %edx
               	addl	0x10(%rdi), %edx
               	movl	%edx, (%rcx,%rax,4)
               	incq	%rax
               	cmpl	$0x14, %eax
               	jb	<addr>
               	retq

<own_element>:
               	xorl	%eax, %eax
               	movl	(%rdi,%rax,4), %ecx
               	addl	0x14(%rdi), %ecx
               	movl	%ecx, (%rdi,%rax,4)
               	movl	0x4(%rdi,%rax,4), %ecx
               	addl	0x14(%rdi), %ecx
               	movl	%ecx, 0x4(%rdi,%rax,4)
               	movl	0x8(%rdi,%rax,4), %ecx
               	addl	0x14(%rdi), %ecx
               	movl	%ecx, 0x8(%rdi,%rax,4)
               	movl	0xc(%rdi,%rax,4), %ecx
               	addl	0x14(%rdi), %ecx
               	movl	%ecx, 0xc(%rdi,%rax,4)
               	addq	$0x4, %rax
               	cmpl	$0x28, %eax
               	jb	<addr>
               	retq

<keep>:
               	xorl	%eax, %eax
               	vpbroadcastq	<rip>, %ymm0
               	movabsq	$0x300000002, %rcx      # imm = 0x300000002
               	vextracti128	$0x0, %ymm0, %xmm15
               	vpinsrq	$0x1, %rcx, %xmm15, %xmm15
               	vinserti128	$0x0, %xmm15, %ymm0, %ymm0
               	movabsq	$0x500000004, %rcx      # imm = 0x500000004
               	vextracti128	$0x1, %ymm0, %xmm15
               	vpinsrq	$0x0, %rcx, %xmm15, %xmm15
               	vinserti128	$0x1, %xmm15, %ymm0, %ymm0
               	movabsq	$0x700000006, %rcx      # imm = 0x700000006
               	vextracti128	$0x1, %ymm0, %xmm15
               	vpinsrq	$0x1, %rcx, %xmm15, %xmm15
               	vinserti128	$0x1, %xmm15, %ymm0, %ymm0
               	vpmulld	<rip>, %ymm0, %ymm1
               	vpaddd	<rip>, %ymm1, %ymm1
               	leaq	(%rdi,%rax), %rcx
               	vmovups	%ymm1, (%rcx)
               	vpaddd	<rip>, %ymm0, %ymm0
               	addq	$0x20, %rax
               	cmpq	$0xa0, %rax
               	jne	<addr>
               	vzeroupper
               	movq	%rdi, <rip> # <addr>
               	retq

<own_array>:
               	subq	$0xb8, %rsp
               	pushq	%r15
               	pushq	%r14
               	pushq	%rbp
               	pushq	%rbx
               	movq	%rdi, %rbp
               	movq	%rcx, %r15
               	movq	%rdx, %rbx
               	movslq	%esi, %r14
               	leaq	0x28(%rsp), %rdi
               	callq	<addr>
               	movq	(%rbp), %rax
               	shlq	$0x2, %r14
               	leaq	(%rax,%r14), %rsi
               	testl	%r15d, %r15d
               	je	<addr>
               	movq	$0x0, 0xc8(%rsp)
               	jmp	<addr>
               	movq	%cs:0xc8(%rsp), %rcx
               	movl	%cs:(%rsi,%rcx,4), %edx
               	movl	0x3c(%rsp), %eax
               	shll	%eax
               	subl	0x4c(%rsp), %eax
               	addl	%edx, %eax
               	movl	%eax, (%rsi,%rcx,4)
               	movq	0xc8(%rsp), %rax
               	incq	%rax
               	movq	%rax, 0xc8(%rsp)
               	movq	0xc8(%rsp), %rax
               	cmpq	%rbx, %rax
               	jb	<addr>
               	xorl	%eax, %eax
               	xorl	%ecx, %ecx
               	imull	$0x1f, %ecx, %edx
               	addl	0x28(%rsp,%rax,4), %edx
               	imull	$0x1f, %edx, %edx
               	addl	0x2c(%rsp,%rax,4), %edx
               	imull	$0x1f, %edx, %edx
               	addl	0x30(%rsp,%rax,4), %edx
               	imull	$0x1f, %edx, %edx
               	movl	%edx, %ecx
               	addl	0x34(%rsp,%rax,4), %ecx
               	addq	$0x4, %rax
               	cmpl	$0x28, %eax
               	jl	<addr>
               	movq	%rcx, %rax
               	popq	%rbx
               	popq	%rbp
               	popq	%r14
               	popq	%r15
               	addq	$0xb8, %rsp
               	retq
               	xorl	%eax, %eax
               	cmpq	$0x10, %rbx
               	jb	<addr>
               	movq	%rbx, %rcx
               	andq	$-0x8, %rcx
               	movq	%rcx, %rdi
               	shlq	$0x2, %rdi
               	leaq	(%rsi,%rdi), %r8
               	leaq	0x28(%rsp), %rdx
               	leaq	0x14(%rdx), %r9
               	leaq	0x18(%rdx), %r10
               	cmpq	%r9, %r8
               	setbe	%dl
               	movzbq	%dl, %rdx
               	cmpq	%rsi, %r10
               	setbe	%r8b
               	movzbq	%r8b, %r8
               	orq	%r8, %rdx
               	leaq	(%rsi,%rdi), %r9
               	leaq	0x28(%rsp), %r8
               	leaq	0x24(%r8), %r10
               	leaq	0x28(%r8), %r11
               	cmpq	%r10, %r9
               	setbe	%r8b
               	movzbq	%r8b, %r8
               	cmpq	%rsi, %r11
               	setbe	%r9b
               	movzbq	%r9b, %r9
               	orq	%r9, %r8
               	andq	%r8, %rdx
               	testq	%rdx, %rdx
               	je	<addr>
               	xorl	%eax, %eax
               	movl	0x3c(%rsp), %edx
               	shll	%edx
               	subl	0x4c(%rsp), %edx
               	vmovd	%edx, %xmm0
               	vpbroadcastd	%xmm0, %ymm0
               	leaq	(%rsi,%rax), %rdx
               	vpaddd	(%rdx), %ymm0, %ymm1
               	vmovups	%ymm1, (%rdx)
               	addq	$0x20, %rax
               	cmpq	%rdi, %rax
               	jne	<addr>
               	vzeroupper
               	movq	%rcx, %rax
               	cmpq	%rbx, %rax
               	jae	<addr>
               	movl	(%rsi,%rax,4), %edx
               	movl	0x3c(%rsp), %ecx
               	shll	%ecx
               	subl	0x4c(%rsp), %ecx
               	addl	%edx, %ecx
               	movl	%ecx, (%rsi,%rax,4)
               	incq	%rax
               	cmpq	%rbx, %rax
               	jb	<addr>
               	jmp	<addr>

<main>:
               	subq	$0x3e8, %rsp            # imm = 0x3E8
               	pushq	%r15
               	pushq	%r14
               	pushq	%rbp
               	pushq	%rbx
               	xorl	%ebx, %ebx
               	leaq	0x30(%rsp), %rax
               	leaq	0x40(%rax), %rbp
               	jmp	<addr>
               	incq	%rbx
               	cmpl	$0x28, %ebx
               	jge	<addr>
               	xorl	%eax, %eax
               	leaq	0x30(%rsp), %rcx
               	leaq	0x170(%rsp), %rdx
               	vmovsd	<rip>, %xmm0
               	xorps	%xmm1, %xmm1
               	cvtsi2sd	%rax, %xmm1
               	vmovsd	<rip>, %xmm2
               	vfmadd231sd	%xmm2, %xmm1, %xmm0 # xmm0 = (xmm1 * xmm2) + xmm0
               	vmovsd	%xmm0, 0x170(%rsp,%rax,8)
               	vmovsd	%xmm0, 0x30(%rsp,%rax,8)
               	leaq	0x2b0(%rsp), %rdx
               	imulq	$0x24924925, %rax, %rcx # imm = 0x24924925
               	shrq	$0x20, %rcx
               	imulq	$0x7, %rcx, %rcx
               	movq	%rax, %rsi
               	subq	%rcx, %rsi
               	leaq	-0x3(%rsi), %rcx
               	xorps	%xmm0, %xmm0
               	cvtsi2sd	%rcx, %xmm0
               	vmovsd	%xmm0, 0x2b0(%rsp,%rax,8)
               	incq	%rax
               	cmpl	$0x28, %eax
               	jl	<addr>
               	leaq	%cs:0x30(%rsp), %rax
               	movq	%rbx, %rcx
               	shlq	$0x3, %rcx
               	leaq	(%rax,%rcx), %rdx
               	movq	%rbp, %rdi
               	leaq	0x2b0(%rsp), %rsi
               	movl	$0x18, %ecx
               	callq	<addr>
               	leaq	0x170(%rsp), %rax
               	movq	$0x0, 0x3f8(%rsp)
               	jmp	<addr>
               	vmovq	0x170(%rsp,%rbx,8), %xmm0
               	movq	0x3f8(%rsp), %rcx
               	vmovq	0x1b0(%rsp,%rcx,8), %xmm1
               	movq	0x3f8(%rsp), %rsi
               	vfmadd132sd	0x2b0(%rsp,%rsi,8), %xmm1, %xmm0 # xmm0 = (xmm0 * mem) + xmm1
               	vmovsd	%xmm0, 0x1b0(%rsp,%rcx,8)
               	movq	0x3f8(%rsp), %rcx
               	incq	%rcx
               	movq	%rcx, 0x3f8(%rsp)
               	movq	0x3f8(%rsp), %rcx
               	cmpq	$0x18, %rcx
               	jb	<addr>
               	leaq	0x30(%rsp), %rdi
               	leaq	0x170(%rsp), %rsi
               	movl	$0x140, %edx            # imm = 0x140
               	callq	<addr>
               	movslq	%eax, %rax
               	testq	%rax, %rax
               	je	<addr>
               	movq	%rbx, %rdx
               	leaq	<rip>, %rdi
               	leaq	<rip>, %rsi
               	movb	$0x0, %al
               	callq	<addr>
               	addl	$0x1, <rip> # <addr>
               	jmp	<addr>
               	xorl	%ebx, %ebx
               	leaq	0x210(%rsp), %rax
               	leaq	0x10(%rax), %r14
               	jmp	<addr>
               	incq	%rbx
               	cmpl	$0x28, %ebx
               	jge	<addr>
               	leaq	0x350(%rsp), %rcx
               	leaq	0x210(%rsp), %rdx
               	xorl	%eax, %eax
               	vpbroadcastq	<rip>, %ymm0
               	movabsq	$0x300000002, %rsi      # imm = 0x300000002
               	vextracti128	$0x0, %ymm0, %xmm15
               	vpinsrq	$0x1, %rsi, %xmm15, %xmm15
               	vinserti128	$0x0, %xmm15, %ymm0, %ymm0
               	movabsq	$0x500000004, %rsi      # imm = 0x500000004
               	vextracti128	$0x1, %ymm0, %xmm15
               	vpinsrq	$0x0, %rsi, %xmm15, %xmm15
               	vinserti128	$0x1, %xmm15, %ymm0, %ymm0
               	movabsq	$0x700000006, %rsi      # imm = 0x700000006
               	vextracti128	$0x1, %ymm0, %xmm15
               	vpinsrq	$0x1, %rsi, %xmm15, %xmm15
               	vinserti128	$0x1, %xmm15, %ymm0, %ymm0
               	vpmulld	<rip>, %ymm0, %ymm1
               	leaq	(%rcx,%rax), %rsi
               	vmovups	%ymm1, (%rsi)
               	leaq	(%rdx,%rax), %rsi
               	vmovups	%ymm1, (%rsi)
               	vpaddd	<rip>, %ymm0, %ymm0
               	addq	$0x20, %rax
               	cmpq	$0xa0, %rax
               	jne	<addr>
               	vzeroupper
               	leaq	0x210(%rsp), %rax
               	movq	%rbx, %rcx
               	shlq	$0x2, %rcx
               	leaq	(%rax,%rcx), %rsi
               	imulq	$0x7, %rbx, %rbp
               	imulq	$0x6666667, %rbp, %rcx  # imm = 0x6666667
               	shrq	$0x20, %rcx
               	imulq	$0x28, %rcx, %rcx
               	subq	%rcx, %rbp
               	movq	%rbp, %rcx
               	shlq	$0x2, %rcx
               	leaq	(%rax,%rcx), %rdx
               	movq	%r14, %rdi
               	movl	$0x1e, %ecx
               	callq	<addr>
               	movl	$0x0, %cs:0x3f0(%rsp)
               	jmp	<addr>
               	movl	0x3f0(%rsp), %ecx
               	addl	$0x4, %ecx
               	movslq	%ecx, %rdx
               	movl	0x3f0(%rsp), %ecx
               	addl	$0x4, %ecx
               	movslq	%ecx, %rcx
               	movl	0x350(%rsp,%rcx,4), %ecx
               	leal	(%rcx,%rcx,2), %ecx
               	addl	0x350(%rsp,%rbx,4), %ecx
               	subl	0x350(%rsp,%rbp,4), %ecx
               	movl	%ecx, 0x350(%rsp,%rdx,4)
               	movl	0x3f0(%rsp), %eax
               	incl	%eax
               	movl	%eax, 0x3f0(%rsp)
               	movl	0x3f0(%rsp), %eax
               	cmpl	$0x1e, %eax
               	jl	<addr>
               	leaq	0x210(%rsp), %rdi
               	leaq	0x350(%rsp), %rsi
               	movl	$0xa0, %edx
               	callq	<addr>
               	movslq	%eax, %rax
               	testq	%rax, %rax
               	je	<addr>
               	movq	%rbx, %rdx
               	leaq	<rip>, %rdi
               	leaq	<rip>, %rsi
               	movb	$0x0, %al
               	callq	<addr>
               	addl	$0x1, <rip> # <addr>
               	nopl	(%rax)
               	jmp	<addr>
               	xorl	%ebx, %ebx
               	movabsq	$0x300000002, %rbp      # imm = 0x300000002
               	leaq	0xd0(%rsp), %rax
               	leaq	0x10(%rax), %r14
               	leaq	0xd0(%rsp), %rax
               	leaq	0x10(%rax), %r15
               	jmp	<addr>
               	incq	%rbx
               	cmpl	$0x2, %ebx
               	jge	<addr>
               	movq	$0x0, %cs:0xd0(%rsp)
               	movq	$0x0, %cs:0xd8(%rsp)
               	movq	$0x0, %cs:0xe0(%rsp)
               	movq	$0x0, %cs:0xe8(%rsp)
               	movq	$0x0, 0xf0(%rsp)
               	movq	$0x0, 0xf8(%rsp)
               	movq	$0x0, 0x100(%rsp)
               	movq	$0x0, 0x108(%rsp)
               	movq	$0x0, 0x110(%rsp)
               	movq	$0x0, 0x118(%rsp)
               	movq	$0x0, 0x120(%rsp)
               	movq	$0x0, 0x128(%rsp)
               	movq	$0x0, 0x130(%rsp)
               	movq	$0x0, 0x138(%rsp)
               	movq	$0x0, 0x140(%rsp)
               	movq	$0x0, 0x148(%rsp)
               	movq	$0x0, 0x150(%rsp)
               	movq	$0x0, 0x158(%rsp)
               	movq	$0x0, 0x160(%rsp)
               	movq	$0x0, 0x168(%rsp)
               	leaq	0x210(%rsp), %rcx
               	xorl	%eax, %eax
               	vpbroadcastq	<rip>, %ymm0
               	vextracti128	$0x0, %ymm0, %xmm15
               	vpinsrq	$0x1, %rbp, %xmm15, %xmm15
               	vinserti128	$0x0, %xmm15, %ymm0, %ymm0
               	movabsq	$0x500000004, %rdx      # imm = 0x500000004
               	vextracti128	$0x1, %ymm0, %xmm15
               	vpinsrq	$0x0, %rdx, %xmm15, %xmm15
               	vinserti128	$0x1, %xmm15, %ymm0, %ymm0
               	movabsq	$0x700000006, %rdx      # imm = 0x700000006
               	vextracti128	$0x1, %ymm0, %xmm15
               	vpinsrq	$0x1, %rdx, %xmm15, %xmm15
               	vinserti128	$0x1, %xmm15, %ymm0, %ymm0
               	leaq	(%rcx,%rax), %rdx
               	vmovups	%ymm0, (%rdx)
               	vpaddd	<rip>, %ymm0, %ymm0
               	addq	$0x20, %rax
               	cmpq	$0xa0, %rax
               	jne	<addr>
               	vzeroupper
               	movl	$0x3, 0xe0(%rsp)
               	testq	%rbx, %rbx
               	je	<addr>
               	movq	%r14, %rax
               	movq	%rax, 0xd8(%rsp)
               	leaq	0xd0(%rsp), %rdi
               	movl	$0x14, %esi
               	callq	<addr>
               	nopl	(%rax)
               	testq	%rbx, %rbx
               	je	<addr>
               	movl	$0x10, %eax
               	leaq	0x350(%rsp), %rdx
               	xorl	%ecx, %ecx
               	vpbroadcastd	<rip>, %ymm0
               	leaq	(%rdx,%rcx), %rsi
               	vmovups	%ymm0, (%rsi)
               	addq	$0x20, %rcx
               	cmpq	$0x40, %rcx
               	jne	<addr>
               	vzeroupper
               	cmpl	$0x14, %eax
               	jge	<addr>
               	movl	$0x6, 0x350(%rsp,%rax,4)
               	incq	%rax
               	cmpl	$0x14, %eax
               	jl	<addr>
               	movq	%r15, %rdi
               	leaq	0x350(%rsp), %rsi
               	movl	$0x50, %edx
               	callq	<addr>
               	movslq	%eax, %rax
               	testq	%rax, %rax
               	je	<addr>
               	movq	%rbx, %rdx
               	leaq	<rip>, %rdi
               	leaq	<rip>, %rsi
               	movb	$0x0, %al
               	callq	<addr>
               	addl	$0x1, <rip> # <addr>
               	jmp	<addr>
               	leaq	0x350(%rsp), %rcx
               	xorl	%eax, %eax
               	vpbroadcastq	<rip>, %ymm0
               	vextracti128	$0x0, %ymm0, %xmm15
               	vpinsrq	$0x1, %rbp, %xmm15, %xmm15
               	vinserti128	$0x0, %xmm15, %ymm0, %ymm0
               	movabsq	$0x500000004, %rdx      # imm = 0x500000004
               	vextracti128	$0x1, %ymm0, %xmm15
               	vpinsrq	$0x0, %rdx, %xmm15, %xmm15
               	vinserti128	$0x1, %xmm15, %ymm0, %ymm0
               	movabsq	$0x700000006, %rdx      # imm = 0x700000006
               	vextracti128	$0x1, %ymm0, %xmm15
               	vpinsrq	$0x1, %rdx, %xmm15, %xmm15
               	vinserti128	$0x1, %xmm15, %ymm0, %ymm0
               	vpbroadcastd	<rip>, %ymm1
               	vpbroadcastd	<rip>, %ymm2
               	vpxor	%xmm3, %xmm3, %xmm3
               	vpcmpgtd	%ymm0, %ymm1, %ymm4
               	vpblendvb	%ymm4, %ymm2, %ymm3, %ymm4
               	vpaddd	%ymm4, %ymm0, %ymm4
               	leaq	(%rcx,%rax), %rdx
               	vmovups	%ymm4, (%rdx)
               	vpaddd	<rip>, %ymm0, %ymm0
               	addq	$0x20, %rax
               	cmpq	$0xa0, %rax
               	jne	<addr>
               	vzeroupper
               	leaq	0x210(%rsp), %rdi
               	leaq	0x350(%rsp), %rsi
               	movl	$0xa0, %edx
               	callq	<addr>
               	movslq	%eax, %rax
               	testq	%rax, %rax
               	je	<addr>
               	movq	%rbx, %rdx
               	leaq	<rip>, %rdi
               	leaq	<rip>, %rsi
               	movb	$0x0, %al
               	callq	<addr>
               	addl	$0x1, <rip> # <addr>
               	jmp	<addr>
               	leaq	0x210(%rsp), %rax
               	jmp	<addr>
               	leaq	<rip>, %rdi # <addr>
               	xorl	%esi, %esi
               	movl	$0x18, %edx
               	xorl	%ecx, %ecx
               	callq	<addr>
               	movl	%eax, 0x2a8(%rsp)
               	leaq	<rip>, %rdi # <addr>
               	xorl	%esi, %esi
               	movl	$0x18, %edx
               	movl	$0x1, %ecx
               	callq	<addr>
               	movl	%eax, 0x3e8(%rsp)
               	leaq	0x2a8(%rsp), %rdi
               	leaq	0x3e8(%rsp), %rsi
               	movl	$0x4, %edx
               	callq	<addr>
               	movslq	%eax, %rax
               	testq	%rax, %rax
               	je	<addr>
               	leaq	<rip>, %rdi
               	leaq	<rip>, %rsi
               	xorl	%edx, %edx
               	movb	$0x0, %al
               	callq	<addr>
               	addl	$0x1, <rip> # <addr>
               	leaq	<rip>, %rdi # <addr>
               	movl	$0x1, %esi
               	movl	$0x18, %edx
               	xorl	%ecx, %ecx
               	callq	<addr>
               	movl	%eax, 0x2a8(%rsp)
               	leaq	<rip>, %rdi # <addr>
               	movl	$0x1, %esi
               	movl	$0x18, %edx
               	movl	$0x1, %ecx
               	callq	<addr>
               	movl	%eax, 0x3e8(%rsp)
               	leaq	0x2a8(%rsp), %rdi
               	leaq	0x3e8(%rsp), %rsi
               	movl	$0x4, %edx
               	callq	<addr>
               	movslq	%eax, %rax
               	testq	%rax, %rax
               	je	<addr>
               	leaq	<rip>, %rdi
               	leaq	<rip>, %rsi
               	movl	$0x1, %edx
               	movb	$0x0, %al
               	callq	<addr>
               	addl	$0x1, <rip> # <addr>
               	leaq	<rip>, %rdi # <addr>
               	movl	$0x2, %esi
               	movl	$0x18, %edx
               	xorl	%ecx, %ecx
               	callq	<addr>
               	movl	%eax, 0x2a8(%rsp)
               	leaq	<rip>, %rdi # <addr>
               	movl	$0x2, %esi
               	movl	$0x18, %edx
               	movl	$0x1, %ecx
               	callq	<addr>
               	movl	%eax, 0x3e8(%rsp)
               	leaq	0x2a8(%rsp), %rdi
               	leaq	0x3e8(%rsp), %rsi
               	movl	$0x4, %edx
               	callq	<addr>
               	movslq	%eax, %rax
               	testq	%rax, %rax
               	je	<addr>
               	leaq	<rip>, %rdi
               	leaq	<rip>, %rsi
               	movl	$0x2, %edx
               	movb	$0x0, %al
               	callq	<addr>
               	addl	$0x1, <rip> # <addr>
               	leaq	<rip>, %rdi # <addr>
               	movl	$0x3, %esi
               	movl	$0x18, %edx
               	xorl	%ecx, %ecx
               	callq	<addr>
               	movl	%eax, 0x2a8(%rsp)
               	leaq	<rip>, %rdi # <addr>
               	movl	$0x3, %esi
               	movl	$0x18, %edx
               	movl	$0x1, %ecx
               	callq	<addr>
               	movl	%eax, 0x3e8(%rsp)
               	leaq	0x2a8(%rsp), %rdi
               	leaq	0x3e8(%rsp), %rsi
               	movl	$0x4, %edx
               	callq	<addr>
               	movslq	%eax, %rax
               	testq	%rax, %rax
               	je	<addr>
               	leaq	<rip>, %rdi
               	leaq	<rip>, %rsi
               	movl	$0x3, %edx
               	movb	$0x0, %al
               	callq	<addr>
               	addl	$0x1, <rip> # <addr>
               	leaq	<rip>, %rdi # <addr>
               	movl	$0x4, %esi
               	movl	$0x18, %edx
               	xorl	%ecx, %ecx
               	callq	<addr>
               	movl	%eax, 0x2a8(%rsp)
               	leaq	<rip>, %rdi # <addr>
               	movl	$0x4, %esi
               	movl	$0x18, %edx
               	movl	$0x1, %ecx
               	callq	<addr>
               	movl	%eax, 0x3e8(%rsp)
               	leaq	0x2a8(%rsp), %rdi
               	leaq	0x3e8(%rsp), %rsi
               	movl	$0x4, %edx
               	callq	<addr>
               	movslq	%eax, %rax
               	testq	%rax, %rax
               	je	<addr>
               	leaq	<rip>, %rdi
               	leaq	<rip>, %rsi
               	movl	$0x4, %edx
               	movb	$0x0, %al
               	callq	<addr>
               	addl	$0x1, <rip> # <addr>
               	leaq	<rip>, %rdi # <addr>
               	movl	$0x5, %esi
               	movl	$0x18, %edx
               	xorl	%ecx, %ecx
               	callq	<addr>
               	movl	%eax, 0x2a8(%rsp)
               	leaq	<rip>, %rdi # <addr>
               	movl	$0x5, %esi
               	movl	$0x18, %edx
               	movl	$0x1, %ecx
               	callq	<addr>
               	movl	%eax, 0x3e8(%rsp)
               	leaq	0x2a8(%rsp), %rdi
               	leaq	0x3e8(%rsp), %rsi
               	movl	$0x4, %edx
               	callq	<addr>
               	movslq	%eax, %rax
               	testq	%rax, %rax
               	je	<addr>
               	leaq	<rip>, %rdi
               	leaq	<rip>, %rsi
               	movl	$0x5, %edx
               	movb	$0x0, %al
               	callq	<addr>
               	addl	$0x1, <rip> # <addr>
               	leaq	<rip>, %rdi # <addr>
               	movl	$0x6, %esi
               	movl	$0x18, %edx
               	xorl	%ecx, %ecx
               	callq	<addr>
               	movl	%eax, 0x2a8(%rsp)
               	leaq	<rip>, %rdi # <addr>
               	movl	$0x6, %esi
               	movl	$0x18, %edx
               	movl	$0x1, %ecx
               	callq	<addr>
               	movl	%eax, 0x3e8(%rsp)
               	leaq	0x2a8(%rsp), %rdi
               	leaq	0x3e8(%rsp), %rsi
               	movl	$0x4, %edx
               	callq	<addr>
               	movslq	%eax, %rax
               	testq	%rax, %rax
               	je	<addr>
               	leaq	<rip>, %rdi
               	leaq	<rip>, %rsi
               	movl	$0x6, %edx
               	movb	$0x0, %al
               	callq	<addr>
               	addl	$0x1, <rip> # <addr>
               	leaq	<rip>, %rdi # <addr>
               	movl	$0x7, %esi
               	movl	$0x18, %edx
               	xorl	%ecx, %ecx
               	callq	<addr>
               	movl	%eax, 0x2a8(%rsp)
               	leaq	<rip>, %rdi # <addr>
               	movl	$0x7, %esi
               	movl	$0x18, %edx
               	movl	$0x1, %ecx
               	callq	<addr>
               	movl	%eax, 0x3e8(%rsp)
               	leaq	0x2a8(%rsp), %rdi
               	leaq	0x3e8(%rsp), %rsi
               	movl	$0x4, %edx
               	callq	<addr>
               	movslq	%eax, %rax
               	testq	%rax, %rax
               	je	<addr>
               	leaq	<rip>, %rdi
               	leaq	<rip>, %rsi
               	movl	$0x7, %edx
               	movb	$0x0, %al
               	callq	<addr>
               	addl	$0x1, <rip> # <addr>
               	leaq	<rip>, %rdi # <addr>
               	movl	$0x8, %esi
               	movl	$0x18, %edx
               	xorl	%ecx, %ecx
               	callq	<addr>
               	movl	%eax, 0x2a8(%rsp)
               	leaq	<rip>, %rdi # <addr>
               	movl	$0x8, %esi
               	movl	$0x18, %edx
               	movl	$0x1, %ecx
               	callq	<addr>
               	movl	%eax, 0x3e8(%rsp)
               	leaq	0x2a8(%rsp), %rdi
               	leaq	0x3e8(%rsp), %rsi
               	movl	$0x4, %edx
               	callq	<addr>
               	movslq	%eax, %rax
               	testq	%rax, %rax
               	je	<addr>
               	leaq	<rip>, %rdi
               	leaq	<rip>, %rsi
               	movl	$0x8, %edx
               	movb	$0x0, %al
               	callq	<addr>
               	addl	$0x1, <rip> # <addr>
               	leaq	<rip>, %rdi # <addr>
               	movl	$0x9, %esi
               	movl	$0x18, %edx
               	xorl	%ecx, %ecx
               	callq	<addr>
               	movl	%eax, 0x2a8(%rsp)
               	leaq	<rip>, %rdi # <addr>
               	movl	$0x9, %esi
               	movl	$0x18, %edx
               	movl	$0x1, %ecx
               	callq	<addr>
               	movl	%eax, 0x3e8(%rsp)
               	leaq	0x2a8(%rsp), %rdi
               	leaq	0x3e8(%rsp), %rsi
               	movl	$0x4, %edx
               	callq	<addr>
               	movslq	%eax, %rax
               	testq	%rax, %rax
               	je	<addr>
               	leaq	<rip>, %rdi
               	leaq	<rip>, %rsi
               	movl	$0x9, %edx
               	movb	$0x0, %al
               	callq	<addr>
               	addl	$0x1, <rip> # <addr>
               	leaq	<rip>, %rdi # <addr>
               	movl	$0xa, %esi
               	movl	$0x18, %edx
               	xorl	%ecx, %ecx
               	callq	<addr>
               	movl	%eax, 0x2a8(%rsp)
               	leaq	<rip>, %rdi # <addr>
               	movl	$0xa, %esi
               	movl	$0x18, %edx
               	movl	$0x1, %ecx
               	callq	<addr>
               	movl	%eax, 0x3e8(%rsp)
               	leaq	0x2a8(%rsp), %rdi
               	leaq	0x3e8(%rsp), %rsi
               	movl	$0x4, %edx
               	callq	<addr>
               	movslq	%eax, %rax
               	testq	%rax, %rax
               	je	<addr>
               	leaq	<rip>, %rdi
               	leaq	<rip>, %rsi
               	movl	$0xa, %edx
               	movb	$0x0, %al
               	callq	<addr>
               	addl	$0x1, <rip> # <addr>
               	leaq	<rip>, %rdi # <addr>
               	movl	$0xb, %esi
               	movl	$0x18, %edx
               	xorl	%ecx, %ecx
               	callq	<addr>
               	movl	%eax, 0x2a8(%rsp)
               	leaq	<rip>, %rdi # <addr>
               	movl	$0xb, %esi
               	movl	$0x18, %edx
               	movl	$0x1, %ecx
               	callq	<addr>
               	movl	%eax, 0x3e8(%rsp)
               	leaq	0x2a8(%rsp), %rdi
               	leaq	0x3e8(%rsp), %rsi
               	movl	$0x4, %edx
               	callq	<addr>
               	movslq	%eax, %rax
               	testq	%rax, %rax
               	je	<addr>
               	leaq	<rip>, %rdi
               	leaq	<rip>, %rsi
               	movl	$0xb, %edx
               	movb	$0x0, %al
               	callq	<addr>
               	addl	$0x1, <rip> # <addr>
               	leaq	<rip>, %rdi # <addr>
               	movl	$0xc, %esi
               	movl	$0x18, %edx
               	xorl	%ecx, %ecx
               	callq	<addr>
               	movl	%eax, 0x2a8(%rsp)
               	leaq	<rip>, %rdi # <addr>
               	movl	$0xc, %esi
               	movl	$0x18, %edx
               	movl	$0x1, %ecx
               	callq	<addr>
               	movl	%eax, 0x3e8(%rsp)
               	leaq	0x2a8(%rsp), %rdi
               	leaq	0x3e8(%rsp), %rsi
               	movl	$0x4, %edx
               	callq	<addr>
               	movslq	%eax, %rax
               	testq	%rax, %rax
               	je	<addr>
               	leaq	<rip>, %rdi
               	leaq	<rip>, %rsi
               	movl	$0xc, %edx
               	movb	$0x0, %al
               	callq	<addr>
               	addl	$0x1, <rip> # <addr>
               	leaq	<rip>, %rdi # <addr>
               	movl	$0xd, %esi
               	movl	$0x18, %edx
               	xorl	%ecx, %ecx
               	callq	<addr>
               	movl	%eax, 0x2a8(%rsp)
               	leaq	<rip>, %rdi # <addr>
               	movl	$0xd, %esi
               	movl	$0x18, %edx
               	movl	$0x1, %ecx
               	callq	<addr>
               	movl	%eax, 0x3e8(%rsp)
               	leaq	0x2a8(%rsp), %rdi
               	leaq	0x3e8(%rsp), %rsi
               	movl	$0x4, %edx
               	callq	<addr>
               	movslq	%eax, %rax
               	testq	%rax, %rax
               	je	<addr>
               	leaq	<rip>, %rdi
               	leaq	<rip>, %rsi
               	movl	$0xd, %edx
               	movb	$0x0, %al
               	callq	<addr>
               	addl	$0x1, <rip> # <addr>
               	leaq	<rip>, %rdi # <addr>
               	movl	$0xe, %esi
               	movl	$0x18, %edx
               	xorl	%ecx, %ecx
               	callq	<addr>
               	movl	%eax, 0x2a8(%rsp)
               	leaq	<rip>, %rdi # <addr>
               	movl	$0xe, %esi
               	movl	$0x18, %edx
               	movl	$0x1, %ecx
               	callq	<addr>
               	movl	%eax, 0x3e8(%rsp)
               	leaq	0x2a8(%rsp), %rdi
               	leaq	0x3e8(%rsp), %rsi
               	movl	$0x4, %edx
               	callq	<addr>
               	movslq	%eax, %rax
               	testq	%rax, %rax
               	je	<addr>
               	leaq	<rip>, %rdi
               	leaq	<rip>, %rsi
               	movl	$0xe, %edx
               	movb	$0x0, %al
               	callq	<addr>
               	addl	$0x1, <rip> # <addr>
               	leaq	<rip>, %rdi # <addr>
               	movl	$0xf, %esi
               	movl	$0x18, %edx
               	xorl	%ecx, %ecx
               	callq	<addr>
               	movl	%eax, 0x2a8(%rsp)
               	leaq	<rip>, %rdi # <addr>
               	movl	$0xf, %esi
               	movl	$0x18, %edx
               	movl	$0x1, %ecx
               	callq	<addr>
               	movl	%eax, 0x3e8(%rsp)
               	leaq	0x2a8(%rsp), %rdi
               	leaq	0x3e8(%rsp), %rsi
               	movl	$0x4, %edx
               	callq	<addr>
               	movslq	%eax, %rax
               	testq	%rax, %rax
               	je	<addr>
               	leaq	<rip>, %rdi
               	leaq	<rip>, %rsi
               	movl	$0xf, %edx
               	movb	$0x0, %al
               	callq	<addr>
               	addl	$0x1, <rip> # <addr>
               	leaq	0x2b0(%rsp), %rax
               	vxorps	%xmm14, %xmm14, %xmm14
               	vmovups	%ymm14, (%rax)
               	vmovups	%ymm14, 0x20(%rax)
               	vmovups	%ymm14, 0x40(%rax)
               	vmovups	%ymm14, 0x60(%rax)
               	vmovups	%ymm14, 0x80(%rax)
               	vmovups	%ymm14, 0xa0(%rax)
               	vmovups	%ymm14, 0xc0(%rax)
               	vmovups	%ymm14, 0xe0(%rax)
               	vmovups	%ymm14, 0x100(%rax)
               	vmovups	%ymm14, 0x120(%rax)
               	vzeroupper
               	movq	%rax, 0x160(%rsp)
               	addq	$0xa0, %rax
               	movq	%rax, 0x168(%rsp)
               	leaq	0x160(%rsp), %rdi
               	movl	$0x3, %esi
               	movl	$0x1e, %edx
               	xorl	%ecx, %ecx
               	callq	<addr>
               	leaq	0x160(%rsp), %rax
               	leaq	0x8(%rax), %rdi
               	movl	$0x3, %esi
               	movl	$0x1e, %edx
               	movl	$0x1, %ecx
               	callq	<addr>
               	leaq	0x2b0(%rsp), %rdi
               	leaq	0xa0(%rdi), %rsi
               	movl	$0xa0, %edx
               	callq	<addr>
               	movslq	%eax, %rax
               	testq	%rax, %rax
               	je	<addr>
               	leaq	<rip>, %rdi
               	leaq	<rip>, %rsi
               	movl	$0x3, %edx
               	movb	$0x0, %al
               	callq	<addr>
               	addl	$0x1, <rip> # <addr>
               	leaq	0x210(%rsp), %rcx
               	xorl	%eax, %eax
               	vpbroadcastd	<rip>, %ymm0
               	leaq	(%rcx,%rax), %rdx
               	vmovups	%ymm0, (%rdx)
               	addq	$0x20, %rax
               	cmpq	$0xa0, %rax
               	jne	<addr>
               	vzeroupper
               	leaq	0x210(%rsp), %rdi
               	movl	$0x28, %esi
               	callq	<addr>
               	xorl	%ebx, %ebx
               	jmp	<addr>
               	incq	%rbx
               	cmpl	$0x28, %ebx
               	jge	<addr>
               	movl	$0x2, %eax
               	movl	$0x3, %ecx
               	cmpl	$0x6, %ebx
               	cmovgeq	%rcx, %rax
               	movl	%eax, 0x28(%rsp)
               	leaq	0x210(%rsp), %rax
               	movq	%rbx, %rcx
               	shlq	$0x2, %rcx
               	leaq	(%rax,%rcx), %rdi
               	leaq	0x28(%rsp), %rsi
               	movl	$0x4, %edx
               	callq	<addr>
               	movslq	%eax, %rax
               	testq	%rax, %rax
               	je	<addr>
               	movq	%rbx, %rdx
               	leaq	<rip>, %rdi
               	leaq	<rip>, %rsi
               	movb	$0x0, %al
               	callq	<addr>
               	addl	$0x1, <rip> # <addr>
               	jmp	<addr>
               	cmpl	$0x0, <rip> # <addr>
               	setne	%al
               	movzbq	%al, %rax
               	popq	%rbx
               	popq	%rbp
               	popq	%r14
               	popq	%r15
               	addq	$0x3e8, %rsp            # imm = 0x3E8
               	retq
