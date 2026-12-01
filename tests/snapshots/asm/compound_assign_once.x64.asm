
compound_assign_once.x64:	file format elf64-x86-64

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
               	subq	$0x30, %rsp
               	pushq	%rbx
               	movl	<rip>, %eax # <addr>
               	movq	%rax, %rcx
               	shlq	$0x39, %rcx
               	sarq	$0x39, %rcx
               	incq	%rcx
               	andq	$0x7f, %rcx
               	andq	$-0x80, %rax
               	orq	%rcx, %rax
               	movl	%eax, <rip> # <addr>
               	shlq	$0x39, %rax
               	sarq	$0x39, %rax
               	cmpl	$0x1, %eax
               	je	<addr>
               	movl	$0x1, %eax
               	testq	%rax, %rax
               	je	<addr>
               	popq	%rbx
               	addq	$0x30, %rsp
               	retq
               	movl	<rip>, %eax # <addr>
               	andq	$-0x80, %rax
               	orq	$0x7d, %rax
               	movq	%rax, %rcx
               	shlq	$0x39, %rcx
               	sarq	$0x39, %rcx
               	movl	%ecx, %ecx
               	shrq	%rcx
               	andq	$0x7f, %rcx
               	andq	$-0x80, %rax
               	orq	%rcx, %rax
               	movl	%eax, <rip> # <addr>
               	movq	%rax, %rcx
               	shlq	$0x39, %rcx
               	sarq	$0x39, %rcx
               	cmpl	$-0x2, %ecx
               	je	<addr>
               	movl	$0x5, %eax
               	testq	%rax, %rax
               	je	<addr>
               	popq	%rbx
               	addq	$0x30, %rsp
               	retq
               	movq	<rip>, %rax # <addr>
               	movabsq	$-0xffffffffff001, %r11 # imm = 0xFFF0000000000FFF
               	andq	%r11, %rax
               	movabsq	$0x7fffffffff000, %rcx  # imm = 0x7FFFFFFFFF000
               	orq	%rax, %rcx
               	movq	%rcx, %rax
               	sarq	$0xc, %rax
               	shlq	$0x18, %rax
               	sarq	$0x18, %rax
               	incq	%rax
               	movabsq	$0xffffffffff, %rdx     # imm = 0xFFFFFFFFFF
               	andq	%rax, %rdx
               	movabsq	$-0xffffffffff001, %r11 # imm = 0xFFF0000000000FFF
               	andq	%r11, %rcx
               	shlq	$0xc, %rdx
               	orq	%rdx, %rcx
               	movq	%rcx, <rip> # <addr>
               	shlq	$0x18, %rax
               	sarq	$0x18, %rax
               	movabsq	$-0x8000000000, %r11    # imm = 0xFFFFFF8000000000
               	cmpq	%r11, %rax
               	je	<addr>
               	movl	$0x10, %eax
               	testq	%rax, %rax
               	je	<addr>
               	popq	%rbx
               	addq	$0x30, %rsp
               	retq
               	movl	<rip>, %eax # <addr>
               	andq	$-0x80, %rax
               	orq	$0x7d, %rax
               	movq	%rax, %rcx
               	shlq	$0x39, %rcx
               	sarq	$0x39, %rcx
               	leaq	(%rcx,%rcx,2), %rcx
               	andq	$0x7f, %rcx
               	andq	$-0x80, %rax
               	orq	%rcx, %rax
               	movl	%eax, <rip> # <addr>
               	shlq	$0x39, %rax
               	sarq	$0x39, %rax
               	cmpl	$-0x9, %eax
               	je	<addr>
               	movl	$0x18, %eax
               	popq	%rbx
               	addq	$0x30, %rsp
               	retq
               	movzbq	<rip>, %rax # <addr>
               	andq	$-0x11, %rax
               	andq	$-0x11, %rax
               	orq	$0x10, %rax
               	movb	%al, <rip> # <addr>
               	sarq	$0x4, %rax
               	andq	$0x1, %rax
               	cmpl	$0x1, %eax
               	je	<addr>
               	movl	$0x1a, %eax
               	jmp	<addr>
               	xorl	%eax, %eax
               	jmp	<addr>
               	movq	%rcx, %rax
               	sarq	$0xc, %rax
               	shlq	$0x18, %rax
               	sarq	$0x18, %rax
               	incq	%rax
               	movabsq	$0xffffffffff, %rdx     # imm = 0xFFFFFFFFFF
               	andq	%rax, %rdx
               	movabsq	$-0xffffffffff001, %r11 # imm = 0xFFF0000000000FFF
               	andq	%r11, %rcx
               	shlq	$0xc, %rdx
               	orq	%rdx, %rcx
               	movq	%rcx, <rip> # <addr>
               	shlq	$0x18, %rax
               	sarq	$0x18, %rax
               	movabsq	$-0x7fffffffff, %r11    # imm = 0xFFFFFF8000000001
               	cmpq	%r11, %rax
               	je	<addr>
               	movl	$0x11, %eax
               	jmp	<addr>
               	movl	<rip>, %eax # <addr>
               	andq	$-0x80, %rax
               	orq	$0x3f, %rax
               	movq	%rax, %rcx
               	shlq	$0x39, %rcx
               	sarq	$0x39, %rcx
               	incq	%rcx
               	movq	%rcx, %rdx
               	andq	$0x7f, %rdx
               	andq	$-0x80, %rax
               	orq	%rdx, %rax
               	movl	%eax, <rip> # <addr>
               	shlq	$0x39, %rcx
               	sarq	$0x39, %rcx
               	cmpl	$-0x40, %ecx
               	jne	<addr>
               	shlq	$0x39, %rax
               	sarq	$0x39, %rax
               	cmpl	$-0x40, %eax
               	je	<addr>
               	movl	$0x12, %eax
               	jmp	<addr>
               	movl	<rip>, %eax # <addr>
               	andq	$-0x80, %rax
               	orq	$0x3c, %rax
               	movl	%eax, <rip> # <addr>
               	movl	<rip>, %eax # <addr>
               	shlq	$0x39, %rax
               	sarq	$0x39, %rax
               	addq	$0xa, %rax
               	movq	%rax, %rdx
               	andq	$0x7f, %rdx
               	movl	<rip>, %ecx # <addr>
               	andq	$-0x80, %rcx
               	orq	%rdx, %rcx
               	movl	%ecx, <rip> # <addr>
               	shlq	$0x39, %rax
               	sarq	$0x39, %rax
               	cmpl	$-0x3a, %eax
               	je	<addr>
               	movl	$0x13, %eax
               	jmp	<addr>
               	movl	<rip>, %eax # <addr>
               	andq	$-0xf81, %rax           # imm = 0xF07F
               	orq	$0xf80, %rax            # imm = 0xF80
               	movl	%eax, <rip> # <addr>
               	movl	<rip>, %eax # <addr>
               	sarq	$0x7, %rax
               	andq	$0x1f, %rax
               	incq	%rax
               	andq	$0x1f, %rax
               	movl	<rip>, %ecx # <addr>
               	andq	$-0xf81, %rcx           # imm = 0xF07F
               	movq	%rax, %rdx
               	shlq	$0x7, %rdx
               	orq	%rdx, %rcx
               	movl	%ecx, <rip> # <addr>
               	testl	%eax, %eax
               	jne	<addr>
               	movl	<rip>, %eax # <addr>
               	sarq	$0x7, %rax
               	testb	$0x1f, %al
               	je	<addr>
               	movl	$0x14, %eax
               	jmp	<addr>
               	movzbq	<rip>, %rax # <addr>
               	andq	$-0x11, %rax
               	orq	$0x10, %rax
               	movb	%al, <rip> # <addr>
               	xorl	%eax, %eax
               	jmp	<addr>
               	andq	$-0x80, %rax
               	orq	$0x7d, %rax
               	movq	%rax, %rcx
               	shlq	$0x39, %rcx
               	sarq	$0x39, %rcx
               	movl	%ecx, %ecx
               	movl	$0xcccccccd, %edx       # imm = 0xCCCCCCCD
               	imulq	%rcx, %rdx
               	shrq	$0x22, %rdx
               	leaq	(%rdx,%rdx,4), %rdx
               	subq	%rdx, %rcx
               	andq	$-0x80, %rax
               	orq	%rcx, %rax
               	movl	%eax, <rip> # <addr>
               	movl	%eax, %ecx
               	shlq	$0x39, %rax
               	sarq	$0x39, %rax
               	cmpl	$0x3, %eax
               	je	<addr>
               	movl	$0x6, %eax
               	jmp	<addr>
               	andq	$-0x80, %rcx
               	orq	$0x3, %rcx
               	movq	%rcx, %rax
               	shlq	$0x39, %rax
               	sarq	$0x39, %rax
               	xorps	%xmm0, %xmm0
               	cvtsi2sd	%rax, %xmm0
               	vmulsd	<rip>, %xmm0, %xmm0
               	cvttsd2si	%xmm0, %rax
               	andq	$0x7f, %rax
               	andq	$-0x80, %rcx
               	orq	%rax, %rcx
               	movl	%ecx, <rip> # <addr>
               	shlq	$0x39, %rcx
               	sarq	$0x39, %rcx
               	cmpl	$0x4, %ecx
               	je	<addr>
               	movl	$0x7, %eax
               	jmp	<addr>
               	xorl	%edx, %edx
               	movzbq	<rip>, %rax # <addr>
               	andq	$-0x11, %rax
               	movq	%rax, %rcx
               	sarq	$0x4, %rcx
               	andq	$0x1, %rcx
               	xorps	%xmm0, %xmm0
               	cvtsi2sd	%rcx, %xmm0
               	vaddsd	<rip>, %xmm0, %xmm0
               	movq	%rdx, %xmm15
               	ucomisd	%xmm15, %xmm0
               	setne	%cl
               	movzbq	%cl, %rcx
               	setp	%r10b
               	movzbq	%r10b, %r10
               	orq	%r10, %rcx
               	andq	$0x1, %rcx
               	andq	$-0x11, %rax
               	shlq	$0x4, %rcx
               	orq	%rcx, %rax
               	movb	%al, <rip> # <addr>
               	sarq	$0x4, %rax
               	andq	$0x1, %rax
               	cmpl	$0x1, %eax
               	je	<addr>
               	movl	$0x8, %eax
               	jmp	<addr>
               	movl	<rip>, %eax # <addr>
               	andq	$-0xf81, %rax           # imm = 0xF07F
               	orq	$0xf00, %rax            # imm = 0xF00
               	movq	%rax, %rcx
               	sarq	$0x7, %rcx
               	andq	$0x1f, %rcx
               	xorps	%xmm0, %xmm0
               	cvtsi2sd	%rcx, %xmm0
               	vsubsd	<rip>, %xmm0, %xmm0
               	cvttsd2si	%xmm0, %rcx
               	andq	$0x1f, %rcx
               	andq	$-0xf81, %rax           # imm = 0xF07F
               	shlq	$0x7, %rcx
               	orq	%rcx, %rax
               	movl	%eax, <rip> # <addr>
               	sarq	$0x7, %rax
               	andq	$0x1f, %rax
               	cmpl	$0x1d, %eax
               	je	<addr>
               	movl	$0x9, %eax
               	jmp	<addr>
               	movq	<rip>, %rax # <addr>
               	movabsq	$-0x1000000000, %r11    # imm = 0xFFFFFFF000000000
               	andq	%r11, %rax
               	movq	%rax, <rip> # <addr>
               	shlq	$0x1c, %rax
               	sarq	$0x1c, %rax
               	movq	%rax, %rcx
               	sarq	$0x3f, %rcx
               	movq	%rcx, %rsi
               	xorq	$0x3, %rsi
               	xorq	%rcx, %rax
               	cmpq	%rcx, %rsi
               	setb	%dil
               	movzbq	%dil, %rdi
               	subq	%rcx, %rsi
               	subq	%rcx, %rax
               	subq	%rdi, %rax
               	movabsq	$-0x8000000000000000, %rbx # imm = 0x8000000000000000
               	andq	%rcx, %rbx
               	testq	%rax, %rax
               	setne	%r8b
               	movzbq	%r8b, %r8
               	movq	%rax, %rcx
               	shrq	$0x20, %rcx
               	testl	%ecx, %ecx
               	setne	%cl
               	movzbq	%cl, %rcx
               	shlq	$0x5, %rcx
               	leaq	0x1(%rcx), %r9
               	shrxq	%rcx, %rax, %rdi
               	movq	%rdi, %rcx
               	shrq	$0x10, %rcx
               	testq	%rcx, %rcx
               	setne	%cl
               	movzbq	%cl, %rcx
               	shlq	$0x4, %rcx
               	addq	%rcx, %r9
               	shrxq	%rcx, %rdi, %rdi
               	movq	%rdi, %rcx
               	shrq	$0x8, %rcx
               	testq	%rcx, %rcx
               	setne	%cl
               	movzbq	%cl, %rcx
               	shlq	$0x3, %rcx
               	addq	%rcx, %r9
               	shrxq	%rcx, %rdi, %rdi
               	movq	%rdi, %rcx
               	shrq	$0x4, %rcx
               	testq	%rcx, %rcx
               	setne	%cl
               	movzbq	%cl, %rcx
               	shlq	$0x2, %rcx
               	addq	%rcx, %r9
               	shrxq	%rcx, %rdi, %rdi
               	movq	%rdi, %rcx
               	shrq	$0x2, %rcx
               	testq	%rcx, %rcx
               	setne	%cl
               	movzbq	%cl, %rcx
               	shlq	%rcx
               	addq	%rcx, %r9
               	shrxq	%rcx, %rdi, %rcx
               	shrq	%rcx
               	testq	%rcx, %rcx
               	setne	%cl
               	movzbq	%cl, %rcx
               	addq	%r9, %rcx
               	imulq	%r8, %rcx
               	movl	$0x40, %edi
               	subq	%rcx, %rdi
               	andq	$0x3f, %rdi
               	movq	$-0x1, %r8
               	shrxq	%rdi, %r8, %rdi
               	testl	%ecx, %ecx
               	setne	%r8b
               	movzbq	%r8b, %r8
               	imulq	%r8, %rdi
               	andq	%rsi, %rdi
               	testq	%rdi, %rdi
               	setne	%r10b
               	movzbq	%r10b, %r10
               	movq	%r10, 0x28(%rsp)
               	movq	%rcx, %rdi
               	andq	$0x3f, %rdi
               	movl	$0x3f, %r9d
               	movq	%r9, %r10
               	subq	%rdi, %r10
               	movq	%rcx, %r8
               	shrq	$0x6, %r8
               	negq	%r8
               	movq	%r8, %r11
               	xorq	$-0x1, %r11
               	movq	%r11, 0x20(%rsp)
               	shrxq	%rdi, %rax, %r11
               	shlxq	%r10, %rax, %r10
               	shlq	%r10
               	shrxq	%rdi, %rsi, %rax
               	orq	%r10, %rax
               	andq	0x20(%rsp), %rax
               	andq	%r8, %r11
               	orq	%r11, %rax
               	orq	0x28(%rsp), %rax
               	xorps	%xmm0, %xmm0
               	movq	%rax, %r10
               	testq	%r10, %r10
               	js	<addr>
               	cvtsi2sd	%r10, %xmm0
               	jmp	<addr>
               	movq	%r10, %r11
               	shrq	%r11
               	andq	$0x1, %r10
               	orq	%r10, %r11
               	cvtsi2sd	%r11, %xmm0
               	addsd	%xmm0, %xmm0
               	leaq	0x3ff(%rcx), %rax
               	shlq	$0x34, %rax
               	orq	%rbx, %rax
               	movq	%rax, %xmm1
               	mulsd	%xmm1, %xmm0
               	vmulsd	<rip>, %xmm0, %xmm0
               	movq	%xmm0, %rax
               	movq	%rax, %rdi
               	sarq	$0x3f, %rdi
               	movabsq	$0x7fffffffffffffff, %rcx # imm = 0x7FFFFFFFFFFFFFFF
               	andq	%rax, %rcx
               	shrq	$0x34, %rcx
               	leaq	-0x3ff(%rcx), %r10
               	movq	%r10, 0x20(%rsp)
               	movabsq	$0xfffffffffffff, %r11  # imm = 0xFFFFFFFFFFFFF
               	andq	%r11, %rax
               	movabsq	$0x10000000000000, %rsi # imm = 0x10000000000000
               	orq	%rax, %rsi
               	subq	$0x433, %rcx            # imm = 0x433
               	movq	%rcx, %r8
               	sarq	$0x3f, %r8
               	xorq	%r8, %rcx
               	subq	%r8, %rcx
               	movq	%rcx, %rax
               	andq	$0x7f, %rax
               	andq	$0x3f, %rcx
               	subq	%rcx, %r9
               	shrq	$0x6, %rax
               	movq	%rax, %r11
               	negq	%r11
               	movq	%r11, %r10
               	xorq	$-0x1, %r10
               	movq	%rsi, 0x28(%rsp)
               	movq	%rsi, %rbx
               	shlxq	%rcx, %rbx, %rbx
               	movq	0x28(%rsp), %rsi
               	shrxq	%r9, %rsi, %rsi
               	shrq	%rsi
               	shlxq	%rcx, %rdx, %rax
               	orq	%rsi, %rax
               	movq	%rbx, %rsi
               	andq	%r10, %rsi
               	andq	%r10, %rax
               	andq	%r11, %rbx
               	orq	%rbx, %rax
               	shrxq	%rcx, %rdx, %rbx
               	shlxq	%r9, %rdx, %r9
               	shlq	%r9
               	movq	%r10, 0x18(%rsp)
               	movq	%rcx, %r10
               	movq	0x28(%rsp), %rcx
               	shrxq	%r10, %rcx, %rcx
               	orq	%r9, %rcx
               	movq	0x18(%rsp), %r10
               	andq	%r10, %rcx
               	andq	%rbx, %r11
               	orq	%r11, %rcx
               	andq	%r10, %rbx
               	movq	%r8, %r9
               	xorq	$-0x1, %r9
               	andq	%r9, %rsi
               	andq	%r8, %rcx
               	orq	%rcx, %rsi
               	andq	%r9, %rax
               	andq	%r8, %rbx
               	orq	%rbx, %rax
               	movq	0x20(%rsp), %r8
               	movq	%r8, %rcx
               	sarq	$0x3f, %rcx
               	xorq	$-0x1, %rcx
               	andq	%rcx, %rsi
               	andq	%rcx, %rax
               	cmpl	$0x80, %r8d
               	setge	%cl
               	movzbq	%cl, %rcx
               	negq	%rcx
               	xorq	%rdi, %rsi
               	xorq	%rdi, %rax
               	cmpq	%rdi, %rsi
               	setb	%r8b
               	movzbq	%r8b, %r8
               	subq	%rdi, %rsi
               	subq	%rdi, %rax
               	subq	%r8, %rax
               	movq	%rdi, %r8
               	xorq	$-0x1, %r8
               	movabsq	$0x7fffffffffffffff, %r9 # imm = 0x7FFFFFFFFFFFFFFF
               	xorq	%rdi, %r9
               	movq	%rcx, %rdi
               	xorq	$-0x1, %rdi
               	andq	%rdi, %rsi
               	andq	%rcx, %r8
               	orq	%r8, %rsi
               	andq	%rdi, %rax
               	andq	%rcx, %r9
               	orq	%r9, %rax
               	movabsq	$0xfffffffff, %rcx      # imm = 0xFFFFFFFFF
               	andq	%rax, %rcx
               	movq	<rip>, %rax # <addr>
               	movabsq	$-0x1000000000, %r11    # imm = 0xFFFFFFF000000000
               	andq	%r11, %rax
               	orq	%rsi, %rdx
               	orq	%rcx, %rax
               	movq	%rdx, <rip> # <addr>
               	movq	%rax, <rip> # <addr>
               	movq	%rdx, %rcx
               	shlq	$0x1c, %rcx
               	shlq	$0x1c, %rax
               	shrq	$0x24, %rdx
               	orq	%rdx, %rax
               	movq	%rax, %rdx
               	sarq	$0x1c, %rdx
               	shrq	$0x1c, %rcx
               	shlq	$0x24, %rax
               	orq	%rax, %rcx
               	xorq	$0x4, %rcx
               	orq	%rdx, %rcx
               	testq	%rcx, %rcx
               	je	<addr>
               	movl	$0xf, %eax
               	jmp	<addr>
               	xorl	%eax, %eax
               	jmp	<addr>
               	movl	<rip>, %eax # <addr>
               	addq	$0x5, %rax
               	movl	%eax, <rip> # <addr>
               	cmpl	$0x5, %eax
               	je	<addr>
               	movl	$0x2, %eax
               	jmp	<addr>
               	movl	<rip>, %eax # <addr>
               	andq	$-0xf81, %rax           # imm = 0xF07F
               	orq	$0x180, %rax            # imm = 0x180
               	movq	%rax, %rcx
               	sarq	$0x7, %rcx
               	andq	$0x1f, %rcx
               	leaq	(%rcx,%rcx,2), %rcx
               	andq	$0x1f, %rcx
               	andq	$-0xf81, %rax           # imm = 0xF07F
               	shlq	$0x7, %rcx
               	orq	%rcx, %rax
               	movl	%eax, <rip> # <addr>
               	sarq	$0x7, %rax
               	andq	$0x1f, %rax
               	cmpl	$0x9, %eax
               	je	<addr>
               	movl	$0x3, %eax
               	jmp	<addr>
               	movl	$0x1, <rip> # <addr>
               	movl	<rip>, %eax # <addr>
               	movq	%rax, %rcx
               	shlq	$0x39, %rcx
               	sarq	$0x39, %rcx
               	incq	%rcx
               	andq	$0x7f, %rcx
               	andq	$-0x80, %rax
               	orq	%rcx, %rax
               	movl	%eax, <rip> # <addr>
               	movl	<rip>, %eax # <addr>
               	incq	%rax
               	movl	%eax, <rip> # <addr>
               	movl	<rip>, %ecx # <addr>
               	movq	%rcx, %rax
               	sarq	$0x7, %rax
               	andq	$0x1f, %rax
               	shlq	%rax
               	andq	$0x1f, %rax
               	andq	$-0xf81, %rcx           # imm = 0xF07F
               	shlq	$0x7, %rax
               	orq	%rax, %rcx
               	movl	%ecx, <rip> # <addr>
               	movl	<rip>, %eax # <addr>
               	incq	%rax
               	movl	%eax, <rip> # <addr>
               	movl	<rip>, %eax # <addr>
               	leaq	(%rax,%rax,2), %rax
               	movl	%eax, <rip> # <addr>
               	movl	<rip>, %eax # <addr>
               	incq	%rax
               	movl	%eax, <rip> # <addr>
               	movq	<rip>, %rcx # <addr>
               	movq	%rcx, %rax
               	sarq	$0xc, %rax
               	shlq	$0x18, %rax
               	sarq	$0x18, %rax
               	decq	%rax
               	movabsq	$0xffffffffff, %r11     # imm = 0xFFFFFFFFFF
               	andq	%r11, %rax
               	movabsq	$-0xffffffffff001, %r11 # imm = 0xFFF0000000000FFF
               	andq	%r11, %rcx
               	shlq	$0xc, %rax
               	orq	%rax, %rcx
               	movq	%rcx, <rip> # <addr>
               	movl	<rip>, %eax # <addr>
               	incq	%rax
               	movl	%eax, <rip> # <addr>
               	movsd	<rip>, %xmm0 # <addr>
               	vaddsd	<rip>, %xmm0, %xmm0
               	movsd	%xmm0, <rip> # <addr>
               	movl	<rip>, %eax # <addr>
               	incq	%rax
               	movl	%eax, <rip> # <addr>
               	movzbq	<rip>, %rax # <addr>
               	andq	$-0x11, %rax
               	orq	$0x10, %rax
               	movb	%al, <rip> # <addr>
               	movl	<rip>, %eax # <addr>
               	cmpl	$0x6, %eax
               	je	<addr>
               	movl	$0x4, %eax
               	jmp	<addr>
               	xorl	%eax, %eax
               	jmp	<addr>
