
int128_divmod.x64:	file format elf64-x86-64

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
               	movq	<rip>, %rsi # <addr>
               	xorl	%r9d, %r9d
               	movq	<rip>, %rdi # <addr>
               	orq	%r9, %rdi
               	movq	$-0x1, %r11
               	movabsq	$0x7fffffffffffffff, %rcx # imm = 0x7FFFFFFFFFFFFFFF
               	movq	<rip>, %r8 # <addr>
               	cmpq	%r8, %rcx
               	jb	<addr>
               	movq	%rcx, %rax
               	xorl	%edx, %edx
               	divq	%r8
               	movq	%rax, %r10
               	imulq	%r8, %rax
               	movq	%rcx, %rdx
               	subq	%rax, %rdx
               	movq	%r11, %rax
               	divq	%r8
               	movq	%r10, 0x18(%rsp)
               	movabsq	$-0x3333333333333334, %r10 # imm = 0xCCCCCCCCCCCCCCCC
               	cmpq	%r10, %rax
               	movq	0x18(%rsp), %r10
               	jne	<addr>
               	movq	%r11, 0x18(%rsp)
               	movabsq	$0xccccccccccccccc, %r11 # imm = 0xCCCCCCCCCCCCCCC
               	movq	%r10, %rax
               	cmpq	%r11, %r10
               	movq	0x18(%rsp), %r11
               	je	<addr>
               	movl	$0x1, %eax
               	popq	%rbx
               	addq	$0x30, %rsp
               	retq
               	movq	<rip>, %r8 # <addr>
               	cmpq	%r8, %rcx
               	jb	<addr>
               	movq	%rcx, %rax
               	xorl	%edx, %edx
               	divq	%r8
               	movq	%rdx, %rcx
               	movq	%rcx, %rdx
               	movq	%r11, %rax
               	divq	%r8
               	imulq	%r8, %rax
               	movq	%r11, %rcx
               	subq	%rax, %rcx
               	cmpq	$0x7, %rcx
               	jne	<addr>
               	movl	$0x3, %r8d
               	movl	$0x1, %edx
               	movabsq	$-0x7fffffffffffffff, %rcx # imm = 0x8000000000000001
               	movq	%rsi, %r10
               	shrq	%r10
               	movq	%rdi, %rax
               	shrq	%rax
               	movq	%rsi, %r11
               	shlq	$0x3f, %r11
               	orq	%r11, %rax
               	movq	%rdx, -0x20(%rsp)
               	movq	%r10, %rdx
               	divq	%rcx
               	movq	%rax, %r10
               	movq	-0x20(%rsp), %rdx
               	testq	%r10, %r10
               	setne	%al
               	movzbq	%al, %rax
               	subq	%rax, %r10
               	movq	%rdx, -0x20(%rsp)
               	movq	%r10, %rax
               	mulq	%r8
               	movq	%rdx, %rcx
               	movq	-0x20(%rsp), %rdx
               	movq	%r10, %rax
               	imulq	%r8, %rax
               	addq	%r10, %rcx
               	cmpq	%rax, %rdi
               	setb	%bl
               	movzbq	%bl, %rbx
               	movq	%rdi, %r11
               	subq	%rax, %r11
               	negq	%rcx
               	addq	%rsi, %rcx
               	subq	%rbx, %rcx
               	testq	%rcx, %rcx
               	sete	%al
               	movzbq	%al, %rax
               	cmpq	$0x1, %rcx
               	sete	%bl
               	movzbq	%bl, %rbx
               	movq	%r10, 0x20(%rsp)
               	cmpq	$0x3, %r11
               	setb	%r10b
               	movzbq	%r10b, %r10
               	movq	%r10, 0x28(%rsp)
               	andq	%r10, %rbx
               	orq	%rbx, %rax
               	xorq	$0x1, %rax
               	movq	0x20(%rsp), %r10
               	addq	%rax, %r10
               	movq	%r9, 0x18(%rsp)
               	movabsq	$-0x7766554433221103, %r9 # imm = 0x8899AABBCCDDEEFD
               	cmpq	%r9, %r10
               	movq	0x18(%rsp), %r9
               	jne	<addr>
               	negl	%eax
               	movq	%r8, %r10
               	andq	%rax, %r10
               	andq	%rdx, %rax
               	cmpq	%r10, %r11
               	setb	%bl
               	movzbq	%bl, %rbx
               	subq	%r10, %r11
               	subq	%rax, %rcx
               	subq	%rbx, %rcx
               	movq	%r9, 0x18(%rsp)
               	movabsq	$0x664421ffddbb9980, %r9 # imm = 0x664421FFDDBB9980
               	movq	%r11, %rax
               	cmpq	%r9, %r11
               	movq	0x18(%rsp), %r9
               	jne	<addr>
               	testq	%rcx, %rcx
               	je	<addr>
               	movl	$0x4, %eax
               	popq	%rbx
               	addq	$0x30, %rsp
               	retq
               	movq	<rip>, %r10 # <addr>
               	movabsq	$-0x7fffffffffffffff, %rcx # imm = 0x8000000000000001
               	movq	%r10, %rax
               	shrq	%rax
               	movq	%rdx, -0x20(%rsp)
               	movq	%r9, %rdx
               	divq	%rcx
               	movq	%rax, %rcx
               	movq	-0x20(%rsp), %rdx
               	testq	%rcx, %rcx
               	setne	%al
               	movzbq	%al, %rax
               	subq	%rax, %rcx
               	movq	%rdx, -0x20(%rsp)
               	movq	%rcx, %rax
               	mulq	%r8
               	movq	%rdx, %r11
               	movq	-0x20(%rsp), %rdx
               	movq	%rcx, %rax
               	imulq	%r8, %rax
               	addq	%rcx, %r11
               	cmpq	%rax, %r10
               	setb	%bl
               	movzbq	%bl, %rbx
               	subq	%rax, %r10
               	movq	%r11, %rax
               	negq	%rax
               	subq	%rbx, %rax
               	testq	%rax, %rax
               	sete	%r11b
               	movzbq	%r11b, %r11
               	cmpq	$0x1, %rax
               	sete	%al
               	movzbq	%al, %rax
               	cmpq	$0x3, %r10
               	setb	%r10b
               	movzbq	%r10b, %r10
               	andq	%r10, %rax
               	orq	%rax, %r11
               	xorq	$0x1, %r11
               	leaq	(%rcx,%r11), %rax
               	testq	%rax, %rax
               	jne	<addr>
               	movq	<rip>, %rcx # <addr>
               	movabsq	$-0x7fffffffffffffff, %r10 # imm = 0x8000000000000001
               	movq	%rcx, %rax
               	shrq	%rax
               	movq	%rdx, -0x20(%rsp)
               	movq	%r9, %rdx
               	divq	%r10
               	movq	-0x20(%rsp), %rdx
               	testq	%rax, %rax
               	setne	%r10b
               	movzbq	%r10b, %r10
               	subq	%r10, %rax
               	movq	%rax, -0x18(%rsp)
               	movq	%rdx, -0x20(%rsp)
               	mulq	%r8
               	movq	%rdx, %rbx
               	movq	-0x20(%rsp), %rdx
               	movq	-0x18(%rsp), %rax
               	movq	%rax, %r10
               	imulq	%r8, %r10
               	addq	%rbx, %rax
               	cmpq	%r10, %rcx
               	setb	%r11b
               	movzbq	%r11b, %r11
               	subq	%r10, %rcx
               	negq	%rax
               	subq	%r11, %rax
               	testq	%rax, %rax
               	sete	%r10b
               	movzbq	%r10b, %r10
               	cmpq	$0x1, %rax
               	sete	%r11b
               	movzbq	%r11b, %r11
               	cmpq	$0x3, %rcx
               	setb	%bl
               	movzbq	%bl, %rbx
               	andl	%ebx, %r11d
               	orl	%r11d, %r10d
               	xorl	$0x1, %r10d
               	movl	%r10d, %ebx
               	negl	%ebx
               	movq	%r8, %r10
               	andq	%rbx, %r10
               	movq	%r10, 0x28(%rsp)
               	andq	%rdx, %rbx
               	movq	0x28(%rsp), %r10
               	cmpq	%r10, %rcx
               	setb	%r11b
               	movzbq	%r11b, %r11
               	subq	%r10, %rcx
               	subq	%rbx, %rax
               	subq	%r11, %rax
               	movq	<rip>, %r10 # <addr>
               	cmpq	%r10, %rcx
               	jne	<addr>
               	testq	%rax, %rax
               	je	<addr>
               	movl	$0x6, %eax
               	popq	%rbx
               	addq	$0x30, %rsp
               	retq
               	movq	<rip>, %r10 # <addr>
               	testq	%rsi, %rsi
               	je	<addr>
               	xorl	%ecx, %ecx
               	cmpq	%r10, %rsi
               	jb	<addr>
               	movq	%rdx, -0x20(%rsp)
               	movq	%rsi, %rax
               	xorl	%edx, %edx
               	divq	%r10
               	movq	%rax, %rcx
               	movq	-0x20(%rsp), %rdx
               	movq	%rcx, %r11
               	imulq	%r10, %r11
               	movq	%rsi, %rax
               	subq	%r11, %rax
               	movq	%rdx, -0x20(%rsp)
               	movq	%rax, %rdx
               	movq	%rdi, %rax
               	divq	%r10
               	movq	-0x20(%rsp), %rdx
               	movq	<rip>, %r10 # <addr>
               	movq	%rax, %r11
               	imulq	%r10, %r11
               	movq	%rdx, -0x20(%rsp)
               	mulq	%r10
               	movq	%rdx, %rax
               	movq	-0x20(%rsp), %rdx
               	imulq	%r10, %rcx
               	leaq	(%rax,%rcx), %r10
               	movq	<rip>, %rcx # <addr>
               	testq	%rsi, %rsi
               	je	<addr>
               	cmpq	%rcx, %rsi
               	jb	<addr>
               	movq	%rdx, -0x20(%rsp)
               	movq	%rsi, %rax
               	xorl	%edx, %edx
               	divq	%rcx
               	movq	%rdx, %rax
               	movq	-0x20(%rsp), %rdx
               	movq	%rdx, -0x20(%rsp)
               	movq	%rax, %rdx
               	movq	%rdi, %rax
               	divq	%rcx
               	movq	-0x20(%rsp), %rdx
               	imulq	%rcx, %rax
               	movq	%rdi, %rcx
               	subq	%rax, %rcx
               	leaq	(%r11,%rcx), %rax
               	cmpq	%r11, %rax
               	setb	%cl
               	movzbq	%cl, %rcx
               	addq	%r10, %rcx
               	xorq	%rdi, %rax
               	xorq	%rsi, %rcx
               	orq	%rcx, %rax
               	testq	%rax, %rax
               	je	<addr>
               	movl	$0xd, %eax
               	popq	%rbx
               	addq	$0x30, %rsp
               	retq
               	movq	<rip>, %r10 # <addr>
               	testq	%rsi, %rsi
               	je	<addr>
               	xorl	%ecx, %ecx
               	cmpq	%r10, %rsi
               	jb	<addr>
               	movq	%rdx, -0x20(%rsp)
               	movq	%rsi, %rax
               	xorl	%edx, %edx
               	divq	%r10
               	movq	%rax, %rcx
               	movq	-0x20(%rsp), %rdx
               	movq	%rcx, %rax
               	imulq	%r10, %rax
               	subq	%rax, %rsi
               	movq	%rdx, -0x20(%rsp)
               	movq	%rsi, %rdx
               	movq	%rdi, %rax
               	divq	%r10
               	movq	%rax, %rsi
               	movq	-0x20(%rsp), %rdx
               	movabsq	$-0x7fffffffffffffff, %rdi # imm = 0x8000000000000001
               	movq	%rcx, %r10
               	shrq	%r10
               	movq	%rsi, %rax
               	shrq	%rax
               	movq	%rcx, %r11
               	shlq	$0x3f, %r11
               	orq	%r11, %rax
               	movq	%rdx, -0x20(%rsp)
               	movq	%r10, %rdx
               	divq	%rdi
               	movq	%rax, %rdi
               	movq	-0x20(%rsp), %rdx
               	testq	%rdi, %rdi
               	setne	%al
               	movzbq	%al, %rax
               	subq	%rax, %rdi
               	movq	%rdx, -0x20(%rsp)
               	movq	%rdi, %rax
               	mulq	%r8
               	movq	%rdx, %r10
               	movq	-0x20(%rsp), %rdx
               	movq	%rdi, %rax
               	imulq	%r8, %rax
               	addq	%r10, %rdi
               	cmpq	%rax, %rsi
               	setb	%r10b
               	movzbq	%r10b, %r10
               	subq	%rax, %rsi
               	subq	%rdi, %rcx
               	subq	%r10, %rcx
               	testq	%rcx, %rcx
               	sete	%al
               	movzbq	%al, %rax
               	cmpq	$0x1, %rcx
               	sete	%dil
               	movzbq	%dil, %rdi
               	cmpq	$0x3, %rsi
               	setb	%r10b
               	movzbq	%r10b, %r10
               	andl	%r10d, %edi
               	orl	%edi, %eax
               	xorl	$0x1, %eax
               	negl	%eax
               	movq	%r8, %rdi
               	andq	%rax, %rdi
               	andq	%rdx, %rax
               	cmpq	%rdi, %rsi
               	setb	%dl
               	movzbq	%dl, %rdx
               	subq	%rdi, %rsi
               	subq	%rax, %rcx
               	subq	%rdx, %rcx
               	movabsq	$-0x4292c96669d3a3d8, %r11 # imm = 0xBD6D3699962C5C28
               	movq	%rsi, %rax
               	cmpq	%r11, %rsi
               	jne	<addr>
               	testq	%rcx, %rcx
               	je	<addr>
               	movl	$0xf, %eax
               	popq	%rbx
               	addq	$0x30, %rsp
               	retq
               	movq	%r9, %rax
               	popq	%rbx
               	addq	$0x30, %rsp
               	retq
               	movq	%rdx, -0x20(%rsp)
               	movq	%rdi, %rax
               	xorl	%edx, %edx
               	divq	%r10
               	movq	%rax, %rsi
               	movq	-0x20(%rsp), %rdx
               	xorl	%ecx, %ecx
               	jmp	<addr>
               	movq	%rsi, %rax
               	jmp	<addr>
               	movq	%rdx, -0x20(%rsp)
               	movq	%rdi, %rax
               	xorl	%edx, %edx
               	divq	%rcx
               	movq	%rdx, %rcx
               	movq	-0x20(%rsp), %rdx
               	jmp	<addr>
               	movq	%rsi, %rax
               	jmp	<addr>
               	movq	%rdx, -0x20(%rsp)
               	movq	%rdi, %rax
               	xorl	%edx, %edx
               	divq	%r10
               	movq	-0x20(%rsp), %rdx
               	xorl	%r10d, %r10d
               	movq	%r10, %rcx
               	jmp	<addr>
               	movl	$0x5, %eax
               	popq	%rbx
               	addq	$0x30, %rsp
               	retq
               	movq	%r8, %rax
               	popq	%rbx
               	addq	$0x30, %rsp
               	retq
               	movl	$0x2, %eax
               	popq	%rbx
               	addq	$0x30, %rsp
               	retq
               	movq	%rcx, %rdx
               	movq	%r9, %r10
               	jmp	<addr>
