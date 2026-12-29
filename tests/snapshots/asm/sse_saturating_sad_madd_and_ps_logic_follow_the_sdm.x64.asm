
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

<main>:
               	subq	$0x140, %rsp            # imm = 0x140
               	pushq	%r15
               	pushq	%r14
               	pushq	%r13
               	pushq	%rbp
               	pushq	%rbx
               	xorl	%r13d, %r13d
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
               	xorl	%ecx, %ecx
               	jmp	<addr>
               	movb	%al, 0x110(%rsp,%rcx)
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
               	movups	0x100(%rsp), %xmm0
               	movups	0x110(%rsp), %xmm1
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
               	leaq	0x120(%rsp), %rax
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
               	movzbq	0x100(%rsp,%rcx), %rax
               	movsbq	%al, %rax
               	cmpl	$0x1, %esi
               	jne	<addr>
               	nop
               	testl	%r8d, %r8d
               	jne	<addr>
               	movzbq	0x110(%rsp,%rcx), %rdx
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
               	movzbq	0x120(%rsp,%rcx), %rax
               	movsbq	%al, %rax
               	cmpq	%rdx, %rax
               	je	<addr>
               	jmp	<addr>
               	movzbq	0x120(%rsp,%rcx), %rax
               	jmp	<addr>
               	movl	%ecx, %ebp
               	shll	%ebp
               	movslq	%ebp, %r15
               	movzbq	0x120(%rsp,%r15), %rbp
               	incl	%r15d
               	movslq	%r15d, %r15
               	movzbq	0x120(%rsp,%r15), %rax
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
               	movzbq	0x110(%rsp,%rcx), %rdx
               	jmp	<addr>
               	movl	%ecx, %edx
               	shll	%edx
               	movslq	%edx, %rbp
               	movzbq	0x110(%rsp,%rbp), %rdx
               	incl	%ebp
               	movslq	%ebp, %rbp
               	movzbq	0x110(%rsp,%rbp), %rbp
               	shlq	$0x8, %rbp
               	orq	%rbp, %rdx
               	movswq	%dx, %rbp
               	testq	%rbx, %rbx
               	cmovneq	%rbp, %rdx
               	jmp	<addr>
               	movzbq	0x100(%rsp,%rcx), %rax
               	jmp	<addr>
               	movl	%ecx, %eax
               	shll	%eax
               	movslq	%eax, %rdx
               	movzbq	0x100(%rsp,%rdx), %rax
               	incl	%edx
               	movslq	%edx, %rdx
               	movzbq	0x100(%rsp,%rdx), %rdx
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
               	nop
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
               	movups	0x100(%rsp), %xmm0
               	movups	0x110(%rsp), %xmm1
               	vpsadbw	%xmm1, %xmm0, %xmm2
               	vpmaddubsw	%xmm1, %xmm0, %xmm0
               	movups	%xmm2, 0x150(%rsp)
               	movups	%xmm0, 0x130(%rsp)
               	xorl	%ebx, %ebx
               	movq	%rbx, %r9
               	shlq	$0x3, %r9
               	xorl	%eax, %eax
               	movq	%rax, %rsi
               	leaq	(%r9,%rax), %rdx
               	movzbq	0x100(%rsp,%rdx), %rcx
               	movzbq	0x110(%rsp,%rdx), %rdx
               	movq	%rcx, %r10
               	subq	%rdx, %r10
               	movq	%rdx, %r11
               	subq	%rcx, %r11
               	cmpl	%edx, %ecx
               	cmovleq	%r11, %r10
               	addq	%r10, %rsi
               	incq	%rax
               	cmpl	$0x8, %eax
               	jl	<addr>
               	leaq	%cs:0xf8(%rsp), %rcx
               	leaq	0x150(%rsp), %rax
               	movq	%rbx, %rdx
               	shlq	$0x3, %rdx
               	addq	%rdx, %rax
               	movq	(%rax), %r10
               	movq	%r10, (%rcx)
               	movq	(%rax), %rax
               	cmpq	%rsi, %rax
               	jne	<addr>
               	incq	%rbx
               	cmpl	$0x2, %ebx
               	jl	<addr>
               	xorl	%ecx, %ecx
               	movq	%rcx, %rax
               	shlq	%rax
               	movzbq	0x100(%rsp,%rax), %rdx
               	movzbq	0x110(%rsp,%rax), %rsi
               	movsbq	%sil, %rsi
               	imulq	%rsi, %rdx
               	movzbq	0x101(%rsp,%rax), %rsi
               	movzbq	0x111(%rsp,%rax), %r9
               	movsbq	%r9b, %r9
               	imulq	%r9, %rsi
               	addq	%rdx, %rsi
               	movq	$-0x8000, %rdx          # imm = 0x8000
               	movl	$0x7fff, %r9d           # imm = 0x7FFF
               	cmpl	%edx, %esi
               	jge	<addr>
               	movzbq	0x130(%rsp,%rax), %r9
               	movzbq	0x131(%rsp,%rax), %rax
               	shll	$0x8, %eax
               	orl	%eax, %r9d
               	movswq	%r9w, %rax
               	cmpl	%edx, %eax
               	je	<addr>
               	jmp	<addr>
               	cmpl	%r9d, %esi
               	movq	%rsi, %rdx
               	cmovgq	%r9, %rdx
               	jmp	<addr>
               	incq	%rcx
               	nopl	(%rax)
               	cmpl	$0x8, %ecx
               	jl	<addr>
               	leaq	0x100(%rsp), %rsi
               	movups	0x100(%rsp), %xmm1
               	movups	0x110(%rsp), %xmm0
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
               	movups	%xmm0, 0x140(%rsp)
               	xorl	%eax, %eax
               	testl	%edx, %edx
               	jne	<addr>
               	movzbq	0x100(%rsp,%rax), %rcx
               	movzbq	0x110(%rsp,%rax), %r9
               	andl	%r9d, %ecx
               	movzbq	0x140(%rsp,%rax), %r9
               	cmpl	%ecx, %r9d
               	je	<addr>
               	nopl	(%rax)
               	jmp	<addr>
               	cmpl	$0x1, %edx
               	jne	<addr>
               	movzbq	0x100(%rsp,%rax), %rcx
               	notl	%ecx
               	andl	$0xff, %ecx
               	movzbq	0x110(%rsp,%rax), %r9
               	andl	%r9d, %ecx
               	jmp	<addr>
               	cmpl	$0x2, %edx
               	jne	<addr>
               	movzbq	0x100(%rsp,%rax), %rcx
               	movzbq	0x110(%rsp,%rax), %r9
               	orl	%r9d, %ecx
               	jmp	<addr>
               	movzbq	0x100(%rsp,%rax), %rcx
               	movzbq	0x110(%rsp,%rax), %r9
               	xorl	%r9d, %ecx
               	movzbq	0x140(%rsp,%rax), %r9
               	cmpl	%ecx, %r9d
               	jne	<addr>
               	incq	%rax
               	cmpl	$0x10, %eax
               	jl	<addr>
               	incq	%rdx
               	cmpl	$0x4, %edx
               	jl	<addr>
               	movups	%xmm1, 0x150(%rsp)
               	leaq	%cs:0x150(%rsp), %rdi
               	movl	$0x10, %edx
               	callq	<addr>
               	movslq	%eax, %rax
               	testq	%rax, %rax
               	jne	<addr>
               	incl	%r13d
               	cmpl	$0xc8, %r13d
               	jl	<addr>
               	xorl	%eax, %eax
               	popq	%rbx
               	popq	%rbp
               	popq	%r13
               	popq	%r14
               	popq	%r15
               	addq	$0x140, %rsp            # imm = 0x140
               	retq
               	movl	$0x8c, %eax
               	popq	%rbx
               	popq	%rbp
               	popq	%r13
               	popq	%r14
               	popq	%r15
               	addq	$0x140, %rsp            # imm = 0x140
               	retq
               	movl	$0x8b, %eax
               	popq	%rbx
               	popq	%rbp
               	popq	%r13
               	popq	%r14
               	popq	%r15
               	addq	$0x140, %rsp            # imm = 0x140
               	retq
               	movl	$0x8a, %eax
               	popq	%rbx
               	popq	%rbp
               	popq	%r13
               	popq	%r14
               	popq	%r15
               	addq	$0x140, %rsp            # imm = 0x140
               	retq
