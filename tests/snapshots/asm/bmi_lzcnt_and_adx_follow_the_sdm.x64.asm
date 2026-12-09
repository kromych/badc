
bmi_lzcnt_and_adx_follow_the_sdm.x64:	file format elf64-x86-64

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

<_subborrow_u64>:
               	cmpq	$0x1, %rsi
               	setb	%al
               	movzbq	%al, %rax
               	leaq	-0x1(%rsi), %rdx
               	negq	%rax
               	andl	$0xff, %edi
               	testl	%edi, %edi
               	setne	%sil
               	movzbq	%sil, %rsi
               	cmpq	%rsi, %rdx
               	setb	%dil
               	movzbq	%dil, %rdi
               	subq	%rsi, %rdx
               	subq	%rdi, %rax
               	movq	%rdx, (%rcx)
               	shrq	$0x3f, %rax
               	retq

<main>:
               	subq	$0x40, %rsp
               	pushq	%r13
               	pushq	%r12
               	pushq	%rbx
               	xorl	%edi, %edi
               	movl	<rip>, %r10d # <addr>
               	movl	<rip>, %r11d # <addr>
               	movl	<rip>, %r8d # <addr>
               	movq	<rip>, %rax # <addr>
               	movq	<rip>, %r13 # <addr>
               	movq	<rip>, %rbx # <addr>
               	testq	%r11, %r11
               	je	<addr>
               	bsrl	%r11d, %ecx
               	xorl	$0x1f, %ecx
               	cmpl	$0x20, %ecx
               	jne	<addr>
               	movl	<rip>, %ecx # <addr>
               	testq	%rcx, %rcx
               	je	<addr>
               	bsrl	%ecx, %ecx
               	xorl	$0x1f, %ecx
               	cmpl	$0x1f, %ecx
               	jne	<addr>
               	movl	<rip>, %ecx # <addr>
               	testq	%rcx, %rcx
               	je	<addr>
               	bsrl	%ecx, %ecx
               	xorl	$0x1f, %ecx
               	testl	%ecx, %ecx
               	jne	<addr>
               	testq	%r13, %r13
               	je	<addr>
               	movq	%r10, 0x20(%rsp)
               	movl	$0x7f, %r10d
               	bsrq	%r13, %rcx
               	cmovel	%r10d, %ecx
               	xorl	$0x3f, %ecx
               	cmpl	$0x40, %ecx
               	movq	0x20(%rsp), %r10
               	jne	<addr>
               	testq	%rax, %rax
               	je	<addr>
               	movq	%r10, 0x20(%rsp)
               	movl	$0x7f, %r10d
               	bsrq	%rax, %rcx
               	cmovel	%r10d, %ecx
               	xorl	$0x3f, %ecx
               	cmpl	$0x7, %ecx
               	movq	0x20(%rsp), %r10
               	jne	<addr>
               	testq	%r10, %r10
               	je	<addr>
               	bsfl	%r10d, %ecx
               	cmpl	$0x4, %ecx
               	je	<addr>
               	movl	$0x1, %edi
               	movl	%r10d, %ecx
               	notl	%ecx
               	andl	%r8d, %ecx
               	cmpl	$0xff0f0f0f, %ecx       # imm = 0xFF0F0F0F
               	jne	<addr>
               	movq	%rax, %rcx
               	notq	%rcx
               	movq	%rcx, %rdx
               	andq	%rbx, %rdx
               	cmpq	%rcx, %rdx
               	jne	<addr>
               	movl	%r10d, %ecx
               	negl	%ecx
               	andl	%r10d, %ecx
               	cmpl	$0x10, %ecx
               	jne	<addr>
               	leal	-0x1(%r10), %ecx
               	movl	%r10d, %edx
               	xorl	%ecx, %edx
               	cmpl	$0x1f, %edx
               	jne	<addr>
               	andl	%r10d, %ecx
               	cmpl	$0xf0f0e0, %ecx         # imm = 0xF0F0E0
               	jne	<addr>
               	movl	%r11d, %ecx
               	negl	%ecx
               	andl	%r11d, %ecx
               	testl	%ecx, %ecx
               	jne	<addr>
               	leal	-0x1(%r11), %ecx
               	xorl	%r11d, %ecx
               	cmpl	$-0x1, %ecx
               	jne	<addr>
               	leaq	-0x1(%rax), %rcx
               	andq	%rax, %rcx
               	movq	%r10, 0x20(%rsp)
               	movabsq	$0x123456789abcdee, %r10 # imm = 0x123456789ABCDEE
               	cmpq	%r10, %rcx
               	movq	0x20(%rsp), %r10
               	jne	<addr>
               	movq	<rip>, %rcx # <addr>
               	leaq	-0x1(%rcx), %rdx
               	xorq	%rdx, %rcx
               	cmpq	$-0x1, %rcx
               	je	<addr>
               	orl	$0x2, %edi
               	movq	%r10, %rcx
               	shrq	$0x4, %rcx
               	andl	$0xff, %ecx
               	xorl	$0xf, %ecx
               	testl	%ecx, %ecx
               	jne	<addr>
               	movq	%r10, %rdx
               	shrq	$0x14, %rdx
               	cmpl	$0xf, %edx
               	jne	<addr>
               	testl	%ecx, %ecx
               	jne	<addr>
               	movq	%rax, %rcx
               	shrq	$0x3c, %rcx
               	testl	%ecx, %ecx
               	jne	<addr>
               	movq	%rax, %rcx
               	shrq	$0x8, %rcx
               	andl	$0xffff, %ecx           # imm = 0xFFFF
               	cmpl	$0xabcd, %ecx           # imm = 0xABCD
               	jne	<addr>
               	movl	%r8d, %ecx
               	andl	$0x7fffffff, %ecx       # imm = 0x7FFFFFFF
               	cmpl	$0x7fffffff, %ecx       # imm = 0x7FFFFFFF
               	jne	<addr>
               	movl	%r10d, %ecx
               	andl	$0xff, %ecx
               	cmpl	$0xf0, %ecx
               	jne	<addr>
               	movabsq	$0x7fffffffffffffff, %rcx # imm = 0x7FFFFFFFFFFFFFFF
               	andq	%rbx, %rcx
               	movq	%r10, 0x20(%rsp)
               	movabsq	$0x7fffffffffffffff, %r10 # imm = 0x7FFFFFFFFFFFFFFF
               	cmpq	%r10, %rcx
               	movq	0x20(%rsp), %r10
               	jne	<addr>
               	movl	$0xf0f0f0, %ecx         # imm = 0xF0F0F0
               	xorl	%edx, %edx
               	movl	$0x1, %esi
               	jmp	<addr>
               	shll	%esi
               	leaq	-0x1(%rcx), %r9
               	andq	%r9, %rcx
               	testq	%rcx, %rcx
               	je	<addr>
               	testb	$0x2d, %sil
               	je	<addr>
               	movl	%ecx, %r9d
               	negl	%r9d
               	andl	%ecx, %r9d
               	orl	%r9d, %edx
               	jmp	<addr>
               	cmpl	$0x20d0, %edx           # imm = 0x20D0
               	jne	<addr>
               	xorl	%edx, %edx
               	movl	$0x1, %esi
               	movq	%r11, %rcx
               	jmp	<addr>
               	shll	%esi
               	leaq	-0x1(%rcx), %r9
               	andq	%r9, %rcx
               	testq	%rcx, %rcx
               	je	<addr>
               	movl	%esi, %r9d
               	andq	%r8, %r9
               	testq	%r9, %r9
               	je	<addr>
               	movl	%ecx, %r9d
               	negl	%r9d
               	andl	%ecx, %r9d
               	orl	%r9d, %edx
               	jmp	<addr>
               	testl	%edx, %edx
               	jne	<addr>
               	movl	$0xff00ff, %ecx         # imm = 0xFF00FF
               	xorl	%edx, %edx
               	movl	$0x1, %esi
               	movq	%r10, %r9
               	andq	%rcx, %r9
               	movl	%ecx, %r12d
               	negl	%r12d
               	movl	%r12d, %r12d
               	andq	%r12, %r9
               	movq	%rdx, %r12
               	orq	%rsi, %r12
               	testq	%r9, %r9
               	cmovneq	%r12, %rdx
               	shlq	%rsi
               	leaq	-0x1(%rcx), %r9
               	andq	%r9, %rcx
               	testq	%rcx, %rcx
               	jne	<addr>
               	cmpl	$0xf0f0, %edx           # imm = 0xF0F0
               	jne	<addr>
               	movl	$0x80000001, %ecx       # imm = 0x80000001
               	xorl	%edx, %edx
               	movl	$0x1, %esi
               	movq	%r8, %r9
               	andq	%rcx, %r9
               	movl	%ecx, %r12d
               	negl	%r12d
               	movl	%r12d, %r12d
               	andq	%r12, %r9
               	movq	%rdx, %r12
               	orq	%rsi, %r12
               	testq	%r9, %r9
               	cmovneq	%r12, %rdx
               	shlq	%rsi
               	leaq	-0x1(%rcx), %r9
               	andq	%r9, %rcx
               	testq	%rcx, %rcx
               	jne	<addr>
               	cmpl	$0x3, %edx
               	jne	<addr>
               	movabsq	$-0x100000000000000, %rcx # imm = 0xFF00000000000000
               	xorl	%edx, %edx
               	movl	$0x1, %esi
               	jmp	<addr>
               	shlq	%rsi
               	leaq	-0x1(%rcx), %r9
               	andq	%r9, %rcx
               	testq	%rcx, %rcx
               	je	<addr>
               	movq	%rax, %r9
               	andq	%rsi, %r9
               	testq	%r9, %r9
               	je	<addr>
               	movq	%rcx, %r9
               	negq	%r9
               	andq	%rcx, %r9
               	orq	%r9, %rdx
               	jmp	<addr>
               	movq	%r10, 0x20(%rsp)
               	movabsq	$-0x1100000000000000, %r10 # imm = 0xEF00000000000000
               	movq	%rdx, %rcx
               	cmpq	%r10, %rdx
               	movq	0x20(%rsp), %r10
               	jne	<addr>
               	movabsq	$-0xfffffffffffff10, %rcx # imm = 0xF0000000000000F0
               	xorl	%edx, %edx
               	movl	$0x1, %esi
               	movq	%rax, %r9
               	andq	%rcx, %r9
               	movq	%rcx, %r12
               	negq	%r12
               	andq	%r12, %r9
               	movq	%rdx, %r12
               	orq	%rsi, %r12
               	testq	%r9, %r9
               	cmovneq	%r12, %rdx
               	shlq	%rsi
               	leaq	-0x1(%rcx), %r9
               	andq	%r9, %rcx
               	testq	%rcx, %rcx
               	jne	<addr>
               	cmpq	$0xe, %rdx
               	je	<addr>
               	orl	$0x10, %edi
               	movq	%rbx, %rcx
               	imulq	%rax, %rcx
               	movq	%rax, %r9
               	movq	%rax, -0x18(%rsp)
               	movq	%rbx, %rax
               	mulq	%r9
               	movq	-0x18(%rsp), %rax
               	movq	%r10, 0x20(%rsp)
               	movabsq	$-0x123456789abcdef, %r10 # imm = 0xFEDCBA9876543211
               	cmpq	%r10, %rcx
               	movq	0x20(%rsp), %r10
               	jne	<addr>
               	movq	%r10, 0x20(%rsp)
               	movabsq	$0x123456789abcdee, %r10 # imm = 0x123456789ABCDEE
               	movq	%rdx, %rcx
               	cmpq	%r10, %rdx
               	movq	0x20(%rsp), %r10
               	jne	<addr>
               	movq	%r13, %rcx
               	imulq	%rax, %rcx
               	movq	%rax, %r9
               	movq	%rax, -0x18(%rsp)
               	movq	%r13, %rax
               	mulq	%r9
               	movq	-0x18(%rsp), %rax
               	testq	%rcx, %rcx
               	jne	<addr>
               	testq	%rdx, %rdx
               	je	<addr>
               	orl	$0x20, %edi
               	leaq	0x1(%r8), %rcx
               	movq	%rcx, %rdx
               	shrq	$0x20, %rdx
               	cmpl	$0x1, %edx
               	jne	<addr>
               	testl	%ecx, %ecx
               	jne	<addr>
               	leaq	0x1(%r10), %rcx
               	incq	%rcx
               	movq	%rcx, %rdx
               	shrq	$0x20, %rdx
               	testl	%edx, %edx
               	jne	<addr>
               	leal	0x2(%r10), %edx
               	cmpl	%edx, %ecx
               	jne	<addr>
               	leaq	(%r8,%r8), %rcx
               	incq	%rcx
               	movq	%rcx, %rdx
               	shrq	$0x20, %rdx
               	cmpl	$0x1, %edx
               	jne	<addr>
               	cmpl	%r8d, %ecx
               	je	<addr>
               	orl	$0x40, %edi
               	leaq	-0x1(%r11), %rcx
               	movq	%rcx, %rdx
               	shrq	$0x3f, %rdx
               	cmpl	$0x1, %edx
               	jne	<addr>
               	cmpl	%r8d, %ecx
               	jne	<addr>
               	leaq	(%rbx,%r13), %rcx
               	cmpq	%rbx, %rcx
               	setb	%sil
               	movzbq	%sil, %rsi
               	leaq	0x1(%rcx), %rdx
               	cmpq	%rcx, %rdx
               	setb	%cl
               	movzbq	%cl, %rcx
               	addl	%esi, %ecx
               	movq	%rdx, 0x48(%rsp)
               	cmpl	$0x1, %ecx
               	jne	<addr>
               	testq	%rdx, %rdx
               	jne	<addr>
               	movq	%rax, 0x38(%rsp)
               	movq	%rdi, 0x30(%rsp)
               	movq	%r13, %rsi
               	xorl	%edi, %edi
               	movl	$0x1, %edx
               	leaq	0x48(%rsp), %rcx
               	callq	<addr>
               	movq	%rax, %rcx
               	movq	0x38(%rsp), %rax
               	movq	0x30(%rsp), %rdi
               	andl	$0xff, %ecx
               	cmpl	$0x1, %ecx
               	jne	<addr>
               	movq	0x48(%rsp), %rcx
               	cmpq	%rbx, %rcx
               	jne	<addr>
               	movq	%rax, 0x38(%rsp)
               	movq	%rdi, 0x30(%rsp)
               	movq	%rax, %rsi
               	movl	$0x1, %edi
               	movl	$0x1, %edx
               	leaq	0x48(%rsp), %rcx
               	callq	<addr>
               	movq	%rax, %rcx
               	movq	0x38(%rsp), %rax
               	movq	0x30(%rsp), %rdi
               	testb	$-0x1, %cl
               	jne	<addr>
               	movq	0x48(%rsp), %rcx
               	leaq	-0x2(%rax), %rdx
               	cmpq	%rdx, %rcx
               	jne	<addr>
               	leaq	(%rax,%rax), %rcx
               	cmpq	%rax, %rcx
               	movq	%rcx, 0x48(%rsp)
               	jb	<addr>
               	shlq	%rax
               	cmpq	%rax, %rcx
               	je	<addr>
               	orl	$0x80, %edi
               	movq	%rdi, %rax
               	popq	%rbx
               	popq	%r12
               	popq	%r13
               	addq	$0x40, %rsp
               	retq
               	orl	$0x8, %edi
               	jmp	<addr>
               	orl	$0x4, %edi
               	jmp	<addr>
