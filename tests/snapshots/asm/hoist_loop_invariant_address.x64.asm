
hoist_loop_invariant_address.x64:	file format elf64-x86-64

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

<main>:
               	pushq	%rax
               	xorl	%r9d, %r9d
               	leaq	<rip>, %rdi # <addr>
               	movabsq	$0x100000000, %rax      # imm = 0x100000000
               	movq	%rax, <rip> # <addr>
               	movabsq	$0x900000004, %rax      # imm = 0x900000004
               	movq	%rax, <rip> # <addr>
               	movabsq	$0x1900000010, %rax     # imm = 0x1900000010
               	movq	%rax, <rip> # <addr>
               	movabsq	$0x3100000024, %rax     # imm = 0x3100000024
               	movq	%rax, <rip> # <addr>
               	movabsq	$0x5100000040, %rax     # imm = 0x5100000040
               	movq	%rax, <rip> # <addr>
               	movq	%r9, <rip> # <addr>
               	movq	$0x3b9aca07, <rip> # imm = 0x3B9ACA07
                                                # <addr>
               	movq	$0x7735940e, <rip> # imm = 0x7735940E
                                                # <addr>
               	movl	$0xb2d05e15, %eax       # imm = 0xB2D05E15
               	movq	%rax, <rip> # <addr>
               	movl	$0xee6b281c, %eax       # imm = 0xEE6B281C
               	movq	%rax, <rip> # <addr>
               	movabsq	$0x12a05f223, %rax      # imm = 0x12A05F223
               	movq	%rax, <rip> # <addr>
               	movabsq	$0x165a0bc2a, %rax      # imm = 0x165A0BC2A
               	movq	%rax, <rip> # <addr>
               	movabsq	$0x1a13b8631, %rax      # imm = 0x1A13B8631
               	movq	%rax, <rip> # <addr>
               	leaq	<rip>, %rcx # <addr>
               	movq	%r9, %rax
               	movq	%rax, %rdx
               	shlq	$0x4, %rdx
               	addq	%rcx, %rdx
               	incq	%rax
               	movl	%eax, (%rdx)
               	movq	%rax, %rsi
               	shlq	$0x4, %rsi
               	addq	%rcx, %rsi
               	cmpl	$0x18, %eax
               	cmovgeq	%r9, %rsi
               	movq	%rsi, 0x8(%rdx)
               	cmpl	$0x18, %eax
               	jl	<addr>
               	xorl	%esi, %esi
               	xorl	%ecx, %ecx
               	movq	%rsi, %rax
               	testl	%eax, %eax
               	jle	<addr>
               	imulq	$0x1999999a, %rax, %rdx # imm = 0x1999999A
               	shrq	$0x20, %rdx
               	imulq	$0xa, %rdx, %r8
               	subq	%r8, %rax
               	addl	(%rdi,%rax,4), %ecx
               	movq	%rdx, %rax
               	testl	%eax, %eax
               	jg	<addr>
               	movslq	%ecx, %rax
               	addq	%rax, %r9
               	incq	%rsi
               	cmpl	$0x1f4, %esi            # imm = 0x1F4
               	jl	<addr>
               	cmpq	$0x7b0c, %r9            # imm = 0x7B0C
               	je	<addr>
               	movq	%r9, %rsi
               	leaq	<rip>, %rdi
               	movb	$0x0, %al
               	callq	<addr>
               	movl	$0x1, %eax
               	popq	%r11
               	retq
               	movq	<rip>, %rsi # <addr>
               	movabsq	$-0x768fa0ceed5d701b, %rcx # imm = 0x89705F3112A28FE5
               	movq	%rsi, %rax
               	imulq	%rcx
               	leaq	(%rdx,%rsi), %rax
               	sarq	$0x1d, %rax
               	movq	%rax, %rdx
               	shrq	$0x3f, %rdx
               	leaq	(%rax,%rdx), %r8
               	movq	<rip>, %rdi # <addr>
               	movq	%rdi, %rax
               	imulq	%rcx
               	leaq	(%rdx,%rdi), %rax
               	sarq	$0x1d, %rax
               	movq	%rax, %rdx
               	shrq	$0x3f, %rdx
               	addq	%rdx, %rax
               	leaq	(%r8,%rax), %r9
               	movq	<rip>, %r8 # <addr>
               	movq	%r8, %rax
               	imulq	%rcx
               	leaq	(%rdx,%r8), %rax
               	sarq	$0x1d, %rax
               	movq	%rax, %rdx
               	shrq	$0x3f, %rdx
               	addq	%rdx, %rax
               	addq	%rax, %r9
               	movq	<rip>, %r8 # <addr>
               	movq	%r8, %rax
               	imulq	%rcx
               	leaq	(%rdx,%r8), %rax
               	sarq	$0x1d, %rax
               	movq	%rax, %rdx
               	shrq	$0x3f, %rdx
               	addq	%rdx, %rax
               	addq	%rax, %r9
               	movq	<rip>, %r8 # <addr>
               	movq	%r8, %rax
               	imulq	%rcx
               	leaq	(%rdx,%r8), %rax
               	sarq	$0x1d, %rax
               	movq	%rax, %rdx
               	shrq	$0x3f, %rdx
               	addq	%rdx, %rax
               	leaq	(%r9,%rax), %r8
               	movq	%rsi, %rax
               	imulq	%rcx
               	leaq	(%rdx,%rsi), %rax
               	sarq	$0x1d, %rax
               	movq	%rax, %rdx
               	shrq	$0x3f, %rdx
               	addq	%rdx, %rax
               	addq	%rax, %r8
               	movq	%rdi, %rax
               	imulq	%rcx
               	leaq	(%rdx,%rdi), %rax
               	sarq	$0x1d, %rax
               	movq	%rax, %rdx
               	shrq	$0x3f, %rdx
               	addq	%rdx, %rax
               	leaq	(%r8,%rax), %r9
               	movq	<rip>, %r8 # <addr>
               	movq	%r8, %rax
               	imulq	%rcx
               	leaq	(%rdx,%r8), %rax
               	sarq	$0x1d, %rax
               	movq	%rax, %rdx
               	shrq	$0x3f, %rdx
               	addq	%rdx, %rax
               	addq	%rax, %r9
               	movq	<rip>, %r8 # <addr>
               	movq	%r8, %rax
               	imulq	%rcx
               	leaq	(%rdx,%r8), %rax
               	sarq	$0x1d, %rax
               	movq	%rax, %rdx
               	shrq	$0x3f, %rdx
               	addq	%rdx, %rax
               	addq	%rax, %r9
               	movq	<rip>, %r8 # <addr>
               	movq	%r8, %rax
               	imulq	%rcx
               	leaq	(%rdx,%r8), %rax
               	sarq	$0x1d, %rax
               	movq	%rax, %rdx
               	shrq	$0x3f, %rdx
               	addq	%rdx, %rax
               	leaq	(%r9,%rax), %r8
               	movq	%rsi, %rax
               	imulq	%rcx
               	leaq	(%rdx,%rsi), %rax
               	sarq	$0x1d, %rax
               	movq	%rax, %rdx
               	shrq	$0x3f, %rdx
               	addq	%rdx, %rax
               	addq	%rax, %r8
               	movq	%rdi, %rax
               	imulq	%rcx
               	leaq	(%rdx,%rdi), %rax
               	sarq	$0x1d, %rax
               	movq	%rax, %rdx
               	shrq	$0x3f, %rdx
               	addq	%rdx, %rax
               	leaq	(%r8,%rax), %r9
               	movq	<rip>, %r8 # <addr>
               	movq	%r8, %rax
               	imulq	%rcx
               	leaq	(%rdx,%r8), %rax
               	sarq	$0x1d, %rax
               	movq	%rax, %rdx
               	shrq	$0x3f, %rdx
               	addq	%rdx, %rax
               	addq	%rax, %r9
               	movq	<rip>, %r8 # <addr>
               	movq	%r8, %rax
               	imulq	%rcx
               	leaq	(%rdx,%r8), %rax
               	sarq	$0x1d, %rax
               	movq	%rax, %rdx
               	shrq	$0x3f, %rdx
               	addq	%rdx, %rax
               	addq	%rax, %r9
               	movq	<rip>, %r8 # <addr>
               	movq	%r8, %rax
               	imulq	%rcx
               	leaq	(%rdx,%r8), %rax
               	sarq	$0x1d, %rax
               	movq	%rax, %rdx
               	shrq	$0x3f, %rdx
               	addq	%rdx, %rax
               	addq	%r9, %rax
               	cmpq	$0x1e, %rax
               	je	<addr>
               	movq	%rsi, %rax
               	imulq	%rcx
               	leaq	(%rdx,%rsi), %rax
               	sarq	$0x1d, %rax
               	movq	%rax, %rdx
               	shrq	$0x3f, %rdx
               	leaq	(%rax,%rdx), %r8
               	movq	%rdi, %rax
               	imulq	%rcx
               	leaq	(%rdx,%rdi), %rax
               	sarq	$0x1d, %rax
               	movq	%rax, %rdx
               	shrq	$0x3f, %rdx
               	addq	%rdx, %rax
               	addq	%rax, %r8
               	movq	<rip>, %rdi # <addr>
               	movq	%rdi, %rax
               	imulq	%rcx
               	leaq	(%rdx,%rdi), %rax
               	sarq	$0x1d, %rax
               	movq	%rax, %rdx
               	shrq	$0x3f, %rdx
               	addq	%rdx, %rax
               	addq	%rax, %r8
               	movq	<rip>, %rdi # <addr>
               	movq	%rdi, %rax
               	imulq	%rcx
               	leaq	(%rdx,%rdi), %rax
               	sarq	$0x1d, %rax
               	movq	%rax, %rdx
               	shrq	$0x3f, %rdx
               	addq	%rdx, %rax
               	addq	%rax, %r8
               	movq	<rip>, %rdi # <addr>
               	movq	%rdi, %rax
               	imulq	%rcx
               	leaq	(%rdx,%rdi), %rax
               	sarq	$0x1d, %rax
               	movq	%rax, %rdx
               	shrq	$0x3f, %rdx
               	addq	%rdx, %rax
               	leaq	(%r8,%rax), %rdi
               	movq	%rsi, %rax
               	imulq	%rcx
               	leaq	(%rdx,%rsi), %rax
               	sarq	$0x1d, %rax
               	movq	%rax, %rdx
               	shrq	$0x3f, %rdx
               	addq	%rdx, %rax
               	leaq	(%rdi,%rax), %r8
               	movq	<rip>, %rdi # <addr>
               	movq	%rdi, %rax
               	imulq	%rcx
               	leaq	(%rdx,%rdi), %rax
               	sarq	$0x1d, %rax
               	movq	%rax, %rdx
               	shrq	$0x3f, %rdx
               	addq	%rdx, %rax
               	addq	%rax, %r8
               	movq	<rip>, %rdi # <addr>
               	movq	%rdi, %rax
               	imulq	%rcx
               	leaq	(%rdx,%rdi), %rax
               	sarq	$0x1d, %rax
               	movq	%rax, %rdx
               	shrq	$0x3f, %rdx
               	addq	%rdx, %rax
               	addq	%rax, %r8
               	movq	<rip>, %rdi # <addr>
               	movq	%rdi, %rax
               	imulq	%rcx
               	leaq	(%rdx,%rdi), %rax
               	sarq	$0x1d, %rax
               	movq	%rax, %rdx
               	shrq	$0x3f, %rdx
               	addq	%rdx, %rax
               	addq	%rax, %r8
               	movq	<rip>, %rdi # <addr>
               	movq	%rdi, %rax
               	imulq	%rcx
               	leaq	(%rdx,%rdi), %rax
               	sarq	$0x1d, %rax
               	movq	%rax, %rdx
               	shrq	$0x3f, %rdx
               	addq	%rdx, %rax
               	leaq	(%r8,%rax), %rdi
               	movq	%rsi, %rax
               	imulq	%rcx
               	leaq	(%rdx,%rsi), %rax
               	sarq	$0x1d, %rax
               	movq	%rax, %rdx
               	shrq	$0x3f, %rdx
               	addq	%rdx, %rax
               	addq	%rax, %rdi
               	movq	<rip>, %rsi # <addr>
               	movq	%rsi, %rax
               	imulq	%rcx
               	leaq	(%rdx,%rsi), %rax
               	sarq	$0x1d, %rax
               	movq	%rax, %rdx
               	shrq	$0x3f, %rdx
               	addq	%rdx, %rax
               	addq	%rax, %rdi
               	movq	<rip>, %rsi # <addr>
               	movq	%rsi, %rax
               	imulq	%rcx
               	leaq	(%rdx,%rsi), %rax
               	sarq	$0x1d, %rax
               	movq	%rax, %rdx
               	shrq	$0x3f, %rdx
               	addq	%rdx, %rax
               	addq	%rax, %rdi
               	movq	<rip>, %rsi # <addr>
               	movq	%rsi, %rax
               	imulq	%rcx
               	leaq	(%rdx,%rsi), %rax
               	sarq	$0x1d, %rax
               	movq	%rax, %rdx
               	shrq	$0x3f, %rdx
               	addq	%rdx, %rax
               	addq	%rax, %rdi
               	movq	<rip>, %rsi # <addr>
               	movq	%rsi, %rax
               	imulq	%rcx
               	leaq	(%rdx,%rsi), %rax
               	sarq	$0x1d, %rax
               	movq	%rax, %rcx
               	shrq	$0x3f, %rcx
               	addq	%rcx, %rax
               	leaq	(%rdi,%rax), %rsi
               	leaq	<rip>, %rdi
               	movb	$0x0, %al
               	callq	<addr>
               	movl	$0x2, %eax
               	popq	%r11
               	retq
               	xorl	%ecx, %ecx
               	leaq	<rip>, %rax # <addr>
               	testq	%rax, %rax
               	je	<addr>
               	movslq	(%rax), %rdx
               	addq	%rdx, %rcx
               	movq	0x8(%rax), %rax
               	testq	%rax, %rax
               	jne	<addr>
               	cmpq	$0x12c, %rcx            # imm = 0x12C
               	je	<addr>
               	xorl	%esi, %esi
               	leaq	<rip>, %rax # <addr>
               	testq	%rax, %rax
               	je	<addr>
               	movslq	(%rax), %rcx
               	addq	%rcx, %rsi
               	movq	0x8(%rax), %rax
               	testq	%rax, %rax
               	jne	<addr>
               	leaq	<rip>, %rdi
               	movb	$0x0, %al
               	callq	<addr>
               	movl	$0x3, %eax
               	popq	%r11
               	retq
               	xorl	%eax, %eax
               	movl	<rip>, %ecx # <addr>
               	incl	%ecx
               	movl	%ecx, <rip> # <addr>
               	incl	%eax
               	cmpl	$0x3e8, %eax            # imm = 0x3E8
               	jl	<addr>
               	movl	<rip>, %eax # <addr>
               	cmpl	$0x3e8, %eax            # imm = 0x3E8
               	jne	<addr>
               	movl	<rip>, %eax # <addr>
               	cmpl	$0x3e8, %eax            # imm = 0x3E8
               	je	<addr>
               	movl	<rip>, %esi # <addr>
               	leaq	<rip>, %rdi
               	movb	$0x0, %al
               	callq	<addr>
               	movl	$0x4, %eax
               	popq	%r11
               	retq
               	xorl	%eax, %eax
               	movl	%eax, <rip> # <addr>
               	movq	%rax, %rcx
               	movslq	<rip>, %rdx # <addr>
               	addq	%rdx, %rcx
               	movl	<rip>, %edx # <addr>
               	addl	$0x2, %edx
               	movl	%edx, <rip> # <addr>
               	incl	%eax
               	cmpl	$0x64, %eax
               	jl	<addr>
               	cmpq	$0x26ac, %rcx           # imm = 0x26AC
               	jne	<addr>
               	movl	<rip>, %eax # <addr>
               	cmpl	$0xc8, %eax
               	je	<addr>
               	movl	<rip>, %esi # <addr>
               	leaq	<rip>, %rdi
               	movb	$0x0, %al
               	callq	<addr>
               	movl	$0x5, %eax
               	popq	%r11
               	retq
               	xorps	%xmm1, %xmm1
               	movss	<rip>, %xmm0
               	movss	%xmm0, <rip> # <addr>
               	vaddss	<rip>, %xmm1, %xmm1 # <addr>
               	movss	%xmm0, <rip> # <addr>
               	vaddss	<rip>, %xmm1, %xmm1 # <addr>
               	movss	%xmm0, <rip> # <addr>
               	vaddss	<rip>, %xmm1, %xmm1 # <addr>
               	movss	%xmm0, <rip> # <addr>
               	vaddss	<rip>, %xmm1, %xmm1 # <addr>
               	movss	%xmm0, <rip> # <addr>
               	vaddss	<rip>, %xmm1, %xmm1 # <addr>
               	movss	%xmm0, <rip> # <addr>
               	vaddss	<rip>, %xmm1, %xmm1 # <addr>
               	movss	%xmm0, <rip> # <addr>
               	vaddss	<rip>, %xmm1, %xmm1 # <addr>
               	movss	%xmm0, <rip> # <addr>
               	vaddss	<rip>, %xmm1, %xmm1 # <addr>
               	movss	%xmm0, <rip> # <addr>
               	vaddss	<rip>, %xmm1, %xmm1 # <addr>
               	movss	%xmm0, <rip> # <addr>
               	vaddss	<rip>, %xmm1, %xmm1 # <addr>
               	movss	%xmm0, <rip> # <addr>
               	vaddss	<rip>, %xmm1, %xmm1 # <addr>
               	movss	%xmm0, <rip> # <addr>
               	vaddss	<rip>, %xmm1, %xmm1 # <addr>
               	movss	%xmm0, <rip> # <addr>
               	vaddss	<rip>, %xmm1, %xmm1 # <addr>
               	movss	%xmm0, <rip> # <addr>
               	vaddss	<rip>, %xmm1, %xmm1 # <addr>
               	movss	%xmm0, <rip> # <addr>
               	vaddss	<rip>, %xmm1, %xmm2 # <addr>
               	movss	%xmm0, <rip> # <addr>
               	movss	<rip>, %xmm1 # <addr>
               	addss	%xmm1, %xmm2
               	ucomiss	<rip>, %xmm2
               	jp	<addr>
               	jne	<addr>
               	ucomiss	%xmm0, %xmm1
               	jp	<addr>
               	je	<addr>
               	xorps	%xmm1, %xmm1
               	movss	%xmm0, <rip> # <addr>
               	vaddss	<rip>, %xmm1, %xmm1 # <addr>
               	movss	%xmm0, <rip> # <addr>
               	vaddss	<rip>, %xmm1, %xmm1 # <addr>
               	movss	%xmm0, <rip> # <addr>
               	vaddss	<rip>, %xmm1, %xmm1 # <addr>
               	movss	%xmm0, <rip> # <addr>
               	vaddss	<rip>, %xmm1, %xmm1 # <addr>
               	movss	%xmm0, <rip> # <addr>
               	vaddss	<rip>, %xmm1, %xmm1 # <addr>
               	movss	%xmm0, <rip> # <addr>
               	vaddss	<rip>, %xmm1, %xmm1 # <addr>
               	movss	%xmm0, <rip> # <addr>
               	vaddss	<rip>, %xmm1, %xmm1 # <addr>
               	movss	%xmm0, <rip> # <addr>
               	vaddss	<rip>, %xmm1, %xmm1 # <addr>
               	movss	%xmm0, <rip> # <addr>
               	vaddss	<rip>, %xmm1, %xmm1 # <addr>
               	movss	%xmm0, <rip> # <addr>
               	vaddss	<rip>, %xmm1, %xmm1 # <addr>
               	movss	%xmm0, <rip> # <addr>
               	vaddss	<rip>, %xmm1, %xmm1 # <addr>
               	movss	%xmm0, <rip> # <addr>
               	vaddss	<rip>, %xmm1, %xmm1 # <addr>
               	movss	%xmm0, <rip> # <addr>
               	vaddss	<rip>, %xmm1, %xmm1 # <addr>
               	movss	%xmm0, <rip> # <addr>
               	vaddss	<rip>, %xmm1, %xmm1 # <addr>
               	movss	%xmm0, <rip> # <addr>
               	vaddss	<rip>, %xmm1, %xmm2 # <addr>
               	movss	%xmm0, <rip> # <addr>
               	movss	<rip>, %xmm1 # <addr>
               	vaddss	%xmm1, %xmm2, %xmm0
               	cvtss2sd	%xmm0, %xmm0
               	cvtss2sd	%xmm1, %xmm1
               	leaq	<rip>, %rdi
               	movb	$0x2, %al
               	callq	<addr>
               	movl	$0x6, %eax
               	popq	%r11
               	retq
               	xorl	%eax, %eax
               	leaq	<rip>, %rcx # <addr>
               	movq	%rcx, <rip> # <addr>
               	movq	<rip>, %rdx # <addr>
               	movl	(%rdx), %esi
               	leal	0x1(%rax), %ecx
               	addl	%esi, %eax
               	cmpl	$0xc, %eax
               	jg	<addr>
               	movq	%rcx, %rax
               	movl	(%rdx), %esi
               	leal	0x1(%rax), %ecx
               	addl	%esi, %eax
               	cmpl	$0xc, %eax
               	jle	<addr>
               	cmpl	$0x4, %ecx
               	jne	<addr>
               	leaq	<rip>, %rax # <addr>
               	movq	%rax, <rip> # <addr>
               	movslq	<rip>, %rcx # <addr>
               	testq	%rcx, %rcx
               	je	<addr>
               	addq	$0x4, %rax
               	movq	%rax, <rip> # <addr>
               	movq	<rip>, %rax # <addr>
               	movl	(%rax), %ecx
               	addl	(%rax), %ecx
               	movl	(%rax), %eax
               	addl	%ecx, %eax
               	cmpl	$0x3c, %eax
               	je	<addr>
               	xorl	%eax, %eax
               	leaq	<rip>, %rcx # <addr>
               	movq	%rcx, <rip> # <addr>
               	movq	<rip>, %rcx # <addr>
               	movl	(%rcx), %edx
               	leal	0x1(%rax), %esi
               	addl	%edx, %eax
               	cmpl	$0xc, %eax
               	jg	<addr>
               	movq	%rsi, %rax
               	movl	(%rcx), %edx
               	leal	0x1(%rax), %esi
               	addl	%edx, %eax
               	cmpl	$0xc, %eax
               	jle	<addr>
               	leaq	<rip>, %rax # <addr>
               	movq	%rax, <rip> # <addr>
               	movslq	<rip>, %rcx # <addr>
               	testq	%rcx, %rcx
               	je	<addr>
               	addq	$0x4, %rax
               	movq	%rax, <rip> # <addr>
               	movq	<rip>, %rax # <addr>
               	movl	(%rax), %ecx
               	addl	(%rax), %ecx
               	movl	%ecx, %edx
               	addl	(%rax), %edx
               	leaq	<rip>, %rdi
               	movb	$0x0, %al
               	callq	<addr>
               	movl	$0x7, %eax
               	popq	%r11
               	retq
               	movl	$0x2a, %eax
               	popq	%r11
               	retq
