
sse_saturating_sad_madd_and_ps_logic_follow_the_sdm.x64:	file format elf64-x86-64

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

<check_sad_madd>:
               	subq	$0x30, %rsp
               	pushq	%rbx
               	movups	(%rdi), %xmm0
               	movups	(%rsi), %xmm1
               	vpsadbw	%xmm1, %xmm0, %xmm2
               	vpmaddubsw	%xmm1, %xmm0, %xmm0
               	movups	%xmm2, 0x20(%rsp)
               	xorl	%ebx, %ebx
               	xorl	%eax, %eax
               	movq	%rbx, %r9
               	shlq	$0x3, %r9
               	movq	%rax, %r8
               	leaq	(%r9,%rax), %rdx
               	movzbq	(%rdi,%rdx), %rcx
               	movzbq	(%rsi,%rdx), %rdx
               	movq	%rcx, %r10
               	subq	%rdx, %r10
               	movq	%rdx, %r11
               	subq	%rcx, %r11
               	cmpl	%edx, %ecx
               	cmovleq	%r11, %r10
               	addq	%r10, %r8
               	incq	%rax
               	cmpl	$0x8, %eax
               	jl	<addr>
               	leaq	0x18(%rsp), %rcx
               	leaq	0x20(%rsp), %rax
               	movq	%rbx, %rdx
               	shlq	$0x3, %rdx
               	addq	%rdx, %rax
               	movq	(%rax), %r10
               	movq	%r10, (%rcx)
               	movq	(%rax), %rax
               	cmpq	%r8, %rax
               	jne	<addr>
               	incq	%rbx
               	nopl	(%rax,%rax)
               	cmpl	$0x2, %ebx
               	jl	<addr>
               	movzbq	(%rdi), %rax
               	movzbq	(%rsi), %rcx
               	movsbq	%cl, %rcx
               	imulq	%rcx, %rax
               	movzbq	0x1(%rdi), %rcx
               	movzbq	0x1(%rsi), %rdx
               	movsbq	%dl, %rdx
               	imulq	%rdx, %rcx
               	leaq	(%rax,%rcx), %rdx
               	movq	$-0x8000, %rax          # imm = 0x8000
               	movl	$0x7fff, %ecx           # imm = 0x7FFF
               	cmpl	%eax, %edx
               	jge	<addr>
               	movq	%rax, %rdx
               	vpextrb	$0x0, %xmm0, %r9d
               	vpextrb	$0x1, %xmm0, %r8d
               	shll	$0x8, %r8d
               	orl	%r8d, %r9d
               	movswq	%r9w, %r8
               	cmpl	%edx, %r8d
               	je	<addr>
               	movl	$0x1, %eax
               	popq	%rbx
               	addq	$0x30, %rsp
               	retq
               	movzbq	0x2(%rdi), %rdx
               	movzbq	0x2(%rsi), %r8
               	movsbq	%r8b, %r8
               	imulq	%r8, %rdx
               	movzbq	0x3(%rdi), %r8
               	movzbq	0x3(%rsi), %r9
               	movsbq	%r9b, %r9
               	imulq	%r9, %r8
               	addq	%r8, %rdx
               	cmpl	%eax, %edx
               	jge	<addr>
               	movq	%rax, %rdx
               	vpextrb	$0x2, %xmm0, %r9d
               	vpextrb	$0x3, %xmm0, %r8d
               	shll	$0x8, %r8d
               	orl	%r8d, %r9d
               	movswq	%r9w, %r8
               	cmpl	%edx, %r8d
               	jne	<addr>
               	movzbq	0x4(%rdi), %rdx
               	movzbq	0x4(%rsi), %r8
               	movsbq	%r8b, %r8
               	imulq	%r8, %rdx
               	movzbq	0x5(%rdi), %r8
               	movzbq	0x5(%rsi), %r9
               	movsbq	%r9b, %r9
               	imulq	%r9, %r8
               	addq	%r8, %rdx
               	cmpl	%eax, %edx
               	jge	<addr>
               	movq	%rax, %rdx
               	vpextrb	$0x4, %xmm0, %r9d
               	vpextrb	$0x5, %xmm0, %r8d
               	shll	$0x8, %r8d
               	orl	%r8d, %r9d
               	movswq	%r9w, %r8
               	cmpl	%edx, %r8d
               	jne	<addr>
               	movzbq	0x6(%rdi), %rdx
               	movzbq	0x6(%rsi), %r8
               	movsbq	%r8b, %r8
               	imulq	%r8, %rdx
               	movzbq	0x7(%rdi), %r8
               	movzbq	0x7(%rsi), %r9
               	movsbq	%r9b, %r9
               	imulq	%r9, %r8
               	addq	%r8, %rdx
               	cmpl	%eax, %edx
               	jge	<addr>
               	movq	%rax, %rdx
               	vpextrb	$0x6, %xmm0, %r9d
               	vpextrb	$0x7, %xmm0, %r8d
               	shll	$0x8, %r8d
               	orl	%r8d, %r9d
               	movswq	%r9w, %r8
               	cmpl	%edx, %r8d
               	jne	<addr>
               	movzbq	0x8(%rdi), %rdx
               	movzbq	0x8(%rsi), %r8
               	movsbq	%r8b, %r8
               	imulq	%r8, %rdx
               	movzbq	0x9(%rdi), %r8
               	movzbq	0x9(%rsi), %r9
               	movsbq	%r9b, %r9
               	imulq	%r9, %r8
               	addq	%r8, %rdx
               	cmpl	%eax, %edx
               	jge	<addr>
               	movq	%rax, %rdx
               	vpextrb	$0x8, %xmm0, %r9d
               	vpextrb	$0x9, %xmm0, %r8d
               	shll	$0x8, %r8d
               	orl	%r8d, %r9d
               	movswq	%r9w, %r8
               	cmpl	%edx, %r8d
               	jne	<addr>
               	movzbq	0xa(%rdi), %rdx
               	movzbq	0xa(%rsi), %r8
               	movsbq	%r8b, %r8
               	imulq	%r8, %rdx
               	movzbq	0xb(%rdi), %r8
               	movzbq	0xb(%rsi), %r9
               	movsbq	%r9b, %r9
               	imulq	%r9, %r8
               	addq	%r8, %rdx
               	cmpl	%eax, %edx
               	jge	<addr>
               	movq	%rax, %rdx
               	vpextrb	$0xa, %xmm0, %r9d
               	vpextrb	$0xb, %xmm0, %r8d
               	shll	$0x8, %r8d
               	orl	%r8d, %r9d
               	movswq	%r9w, %r8
               	cmpl	%edx, %r8d
               	jne	<addr>
               	movzbq	0xc(%rdi), %rdx
               	movzbq	0xc(%rsi), %r8
               	movsbq	%r8b, %r8
               	imulq	%r8, %rdx
               	movzbq	0xd(%rdi), %r8
               	movzbq	0xd(%rsi), %r9
               	movsbq	%r9b, %r9
               	imulq	%r9, %r8
               	addq	%r8, %rdx
               	cmpl	%eax, %edx
               	jge	<addr>
               	movq	%rax, %rdx
               	vpextrb	$0xc, %xmm0, %r9d
               	vpextrb	$0xd, %xmm0, %r8d
               	shll	$0x8, %r8d
               	orl	%r8d, %r9d
               	movswq	%r9w, %r8
               	cmpl	%edx, %r8d
               	jne	<addr>
               	movzbq	0xe(%rdi), %rdx
               	movzbq	0xe(%rsi), %r8
               	movsbq	%r8b, %r8
               	imulq	%r8, %rdx
               	movzbq	0xf(%rdi), %rdi
               	movzbq	0xf(%rsi), %rsi
               	movsbq	%sil, %rsi
               	imulq	%rsi, %rdi
               	addq	%rdi, %rdx
               	cmpl	%eax, %edx
               	jge	<addr>
               	vpextrb	$0xe, %xmm0, %edx
               	vpextrb	$0xf, %xmm0, %ecx
               	shll	$0x8, %ecx
               	orl	%ecx, %edx
               	movswq	%dx, %rcx
               	cmpl	%eax, %ecx
               	jne	<addr>
               	xorl	%eax, %eax
               	popq	%rbx
               	addq	$0x30, %rsp
               	retq
               	cmpl	%ecx, %edx
               	movq	%rdx, %rax
               	cmovgq	%rcx, %rax
               	jmp	<addr>
               	cmpl	%ecx, %edx
               	cmovgq	%rcx, %rdx
               	jmp	<addr>
               	cmpl	%ecx, %edx
               	cmovgq	%rcx, %rdx
               	jmp	<addr>
               	cmpl	%ecx, %edx
               	cmovgq	%rcx, %rdx
               	jmp	<addr>
               	cmpl	%ecx, %edx
               	cmovgq	%rcx, %rdx
               	jmp	<addr>
               	cmpl	%ecx, %edx
               	cmovgq	%rcx, %rdx
               	jmp	<addr>
               	cmpl	%ecx, %edx
               	cmovgq	%rcx, %rdx
               	jmp	<addr>
               	cmpl	%ecx, %edx
               	cmovgq	%rcx, %rdx
               	jmp	<addr>
               	movl	$0x1, %eax
               	popq	%rbx
               	addq	$0x30, %rsp
               	retq

<main>:
               	subq	$0x110, %rsp            # imm = 0x110
               	pushq	%r15
               	pushq	%r14
               	pushq	%r13
               	pushq	%rbp
               	pushq	%rbx
               	xorl	%r13d, %r13d
               	xorl	%ecx, %ecx
               	jmp	<addr>
               	movb	%al, 0xf0(%rsp,%rcx)
               	incq	%rcx
               	cmpl	$0x10, %ecx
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
               	andl	$0xff, %eax
               	jmp	<addr>
               	xorl	%ecx, %ecx
               	jmp	<addr>
               	movb	%al, 0x100(%rsp,%rcx)
               	incq	%rcx
               	cmpl	$0x10, %ecx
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
               	andl	$0xff, %eax
               	jmp	<addr>
               	movups	0xf0(%rsp), %xmm0
               	movups	0x100(%rsp), %xmm1
               	vpaddsb	%xmm1, %xmm0, %xmm2
               	movups	%xmm2, 0x30(%rsp)
               	vpaddsw	%xmm1, %xmm0, %xmm2
               	movups	%xmm2, 0x40(%rsp)
               	vpaddusb	%xmm1, %xmm0, %xmm2
               	movups	%xmm2, 0x50(%rsp)
               	vpaddusw	%xmm1, %xmm0, %xmm2
               	movups	%xmm2, 0x60(%rsp)
               	vpsubsb	%xmm1, %xmm0, %xmm2
               	movups	%xmm2, 0x70(%rsp)
               	vpsubsw	%xmm1, %xmm0, %xmm2
               	movups	%xmm2, 0x80(%rsp)
               	vpsubusb	%xmm1, %xmm0, %xmm2
               	movups	%xmm2, 0x90(%rsp)
               	vpsubusw	%xmm1, %xmm0, %xmm0
               	movups	%xmm0, 0xa0(%rsp)
               	xorl	%r9d, %r9d
               	movl	$0x2, %esi
               	movl	$0x1, %eax
               	testb	$0x1, %r9b
               	cmoveq	%rax, %rsi
               	movl	%r9d, %r8d
               	andl	$0x2, %r8d
               	testl	%r8d, %r8d
               	sete	%bl
               	movzbq	%bl, %rbx
               	testl	%r8d, %r8d
               	jne	<addr>
               	movl	$0x1, %eax
               	movq	%rsi, %rcx
               	shlq	$0x3, %rcx
               	decq	%rcx
               	shlxq	%rcx, %rax, %rax
               	movq	%rax, %rdi
               	negq	%rdi
               	testl	%r8d, %r8d
               	jne	<addr>
               	movl	$0x1, %eax
               	movq	%rsi, %rcx
               	shlq	$0x3, %rcx
               	decq	%rcx
               	shlxq	%rcx, %rax, %rax
               	leaq	-0x1(%rax), %r14
               	leaq	0x110(%rsp), %rax
               	leaq	0x30(%rsp), %rcx
               	movq	%r9, %rdx
               	shlq	$0x4, %rdx
               	addq	%rdx, %rcx
               	movups	(%rcx), %xmm14
               	movups	%xmm14, (%rax)
               	xorl	%ecx, %ecx
               	movl	$0x10, %eax
               	cltd
               	idivl	%esi
               	cmpl	%eax, %ecx
               	jge	<addr>
               	cmpl	$0x1, %esi
               	jne	<addr>
               	nop
               	testl	%r8d, %r8d
               	jne	<addr>
               	movzbq	0xf0(%rsp,%rcx), %rax
               	movsbq	%al, %rax
               	cmpl	$0x1, %esi
               	jne	<addr>
               	nop
               	testl	%r8d, %r8d
               	jne	<addr>
               	movzbq	0x100(%rsp,%rcx), %rdx
               	movsbq	%dl, %rdx
               	movq	%rax, %rbp
               	subq	%rdx, %rbp
               	addq	%rdx, %rax
               	cmpl	$0x4, %r9d
               	cmovgeq	%rbp, %rax
               	cmpq	%rdi, %rax
               	jge	<addr>
               	movq	%rdi, %rdx
               	cmpl	$0x1, %esi
               	jne	<addr>
               	testl	%r8d, %r8d
               	jne	<addr>
               	movzbq	0x110(%rsp,%rcx), %rax
               	movsbq	%al, %rax
               	cmpq	%rdx, %rax
               	je	<addr>
               	jmp	<addr>
               	movzbq	0x110(%rsp,%rcx), %rax
               	jmp	<addr>
               	movq	%rcx, %r15
               	shlq	%r15
               	movzbq	0x110(%rsp,%r15), %rbp
               	movzbq	0x111(%rsp,%r15), %rax
               	shlq	$0x8, %rax
               	orq	%rax, %rbp
               	movswq	%bp, %rax
               	testq	%rbx, %rbx
               	cmoveq	%rbp, %rax
               	jmp	<addr>
               	cmpq	%r14, %rax
               	movq	%rax, %rdx
               	cmovgq	%r14, %rdx
               	jmp	<addr>
               	movzbq	0x100(%rsp,%rcx), %rdx
               	jmp	<addr>
               	movq	%rcx, %rbp
               	shlq	%rbp
               	movzbq	0x100(%rsp,%rbp), %rdx
               	movzbq	0x101(%rsp,%rbp), %rbp
               	shlq	$0x8, %rbp
               	orq	%rbp, %rdx
               	movswq	%dx, %rbp
               	testq	%rbx, %rbx
               	cmovneq	%rbp, %rdx
               	jmp	<addr>
               	movzbq	0xf0(%rsp,%rcx), %rax
               	jmp	<addr>
               	movq	%rcx, %rdx
               	shlq	%rdx
               	movzbq	0xf0(%rsp,%rdx), %rax
               	movzbq	0xf1(%rsp,%rdx), %rdx
               	shlq	$0x8, %rdx
               	orq	%rdx, %rax
               	movswq	%ax, %rdx
               	testq	%rbx, %rbx
               	cmovneq	%rdx, %rax
               	jmp	<addr>
               	incq	%rcx
               	movl	$0x10, %eax
               	cltd
               	idivl	%esi
               	cmpl	%eax, %ecx
               	jl	<addr>
               	jmp	<addr>
               	movl	$0x1, %eax
               	movq	%rsi, %rcx
               	shlq	$0x3, %rcx
               	shlxq	%rcx, %rax, %rax
               	leaq	-0x1(%rax), %r14
               	jmp	<addr>
               	xorl	%edi, %edi
               	jmp	<addr>
               	incq	%r9
               	cmpl	$0x8, %r9d
               	jl	<addr>
               	leaq	0xf0(%rsp), %rdi
               	leaq	0x100(%rsp), %rsi
               	callq	<addr>
               	testl	%eax, %eax
               	jne	<addr>
               	movups	0xf0(%rsp), %xmm1
               	movups	0x100(%rsp), %xmm0
               	vandps	%xmm0, %xmm1, %xmm2
               	movups	%xmm2, 0xb0(%rsp)
               	vandnps	%xmm0, %xmm1, %xmm2
               	movups	%xmm2, 0xc0(%rsp)
               	vorps	%xmm0, %xmm1, %xmm2
               	movups	%xmm2, 0xd0(%rsp)
               	vxorps	%xmm0, %xmm1, %xmm0
               	movups	%xmm0, 0xe0(%rsp)
               	xorl	%edx, %edx
               	leaq	0xb0(%rsp), %rax
               	movq	%rdx, %rcx
               	shlq	$0x4, %rcx
               	addq	%rcx, %rax
               	movups	(%rax), %xmm0
               	movups	%xmm0, 0x120(%rsp)
               	xorl	%eax, %eax
               	testl	%edx, %edx
               	jne	<addr>
               	movzbq	%cs:0xf0(%rsp,%rax), %rcx
               	movzbq	%cs:0x100(%rsp,%rax), %r9
               	andl	%r9d, %ecx
               	movzbq	0x120(%rsp,%rax), %r9
               	cmpl	%ecx, %r9d
               	je	<addr>
               	jmp	<addr>
               	cmpl	$0x1, %edx
               	jne	<addr>
               	movzbq	0xf0(%rsp,%rax), %rcx
               	notl	%ecx
               	andl	$0xff, %ecx
               	movzbq	0x100(%rsp,%rax), %r9
               	andl	%r9d, %ecx
               	jmp	<addr>
               	cmpl	$0x2, %edx
               	jne	<addr>
               	movzbq	0xf0(%rsp,%rax), %rcx
               	movzbq	0x100(%rsp,%rax), %r9
               	orl	%r9d, %ecx
               	jmp	<addr>
               	movzbq	0xf0(%rsp,%rax), %rcx
               	movzbq	0x100(%rsp,%rax), %r9
               	xorl	%r9d, %ecx
               	movzbq	0x120(%rsp,%rax), %r9
               	cmpl	%ecx, %r9d
               	jne	<addr>
               	incq	%rax
               	nopl	(%rax,%rax)
               	cmpl	$0x10, %eax
               	jl	<addr>
               	incq	%rdx
               	cmpl	$0x4, %edx
               	jl	<addr>
               	vmovq	%xmm1, %rax
               	xorq	0xf0(%rsp), %rax
               	vpextrq	$0x1, %xmm1, %rcx
               	xorq	0xf8(%rsp), %rcx
               	orq	%rcx, %rax
               	testq	%rax, %rax
               	jne	<addr>
               	incl	%r13d
               	nopl	(%rax,%rax)
               	cmpl	$0xc8, %r13d
               	jl	<addr>
               	xorl	%eax, %eax
               	popq	%rbx
               	popq	%rbp
               	popq	%r13
               	popq	%r14
               	popq	%r15
               	addq	$0x110, %rsp            # imm = 0x110
               	retq
               	movl	$0x8c, %eax
               	popq	%rbx
               	popq	%rbp
               	popq	%r13
               	popq	%r14
               	popq	%r15
               	addq	$0x110, %rsp            # imm = 0x110
               	retq
               	movl	$0x8b, %eax
               	popq	%rbx
               	popq	%rbp
               	popq	%r13
               	popq	%r14
               	popq	%r15
               	addq	$0x110, %rsp            # imm = 0x110
               	retq
               	movl	$0x8a, %eax
               	popq	%rbx
               	popq	%rbp
               	popq	%r13
               	popq	%r14
               	popq	%r15
               	addq	$0x110, %rsp            # imm = 0x110
               	retq
