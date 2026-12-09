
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
               	subq	$0x38, %rsp
               	movq	<rip>, %rsi # <addr>
               	xorl	%edi, %edi
               	movq	<rip>, %r8 # <addr>
               	orq	%rdi, %r8
               	movq	$-0x1, %r10
               	movabsq	$0x7fffffffffffffff, %rcx # imm = 0x7FFFFFFFFFFFFFFF
               	movq	<rip>, %r9 # <addr>
               	cmpq	%r9, %rcx
               	jb	<addr>
               	movq	%rcx, %rax
               	xorl	%edx, %edx
               	divq	%r9
               	movq	%rax, %r11
               	movq	%r11, %rax
               	imulq	%r9, %rax
               	movq	%rcx, %rdx
               	subq	%rax, %rdx
               	movq	%r10, %rax
               	divq	%r9
               	movq	%r10, 0x8(%rsp)
               	movabsq	$-0x3333333333333334, %r10 # imm = 0xCCCCCCCCCCCCCCCC
               	cmpq	%r10, %rax
               	movq	0x8(%rsp), %r10
               	jne	<addr>
               	movq	%r10, 0x8(%rsp)
               	movabsq	$0xccccccccccccccc, %r10 # imm = 0xCCCCCCCCCCCCCCC
               	movq	%r11, %rax
               	cmpq	%r10, %r11
               	movq	0x8(%rsp), %r10
               	je	<addr>
               	movl	$0x1, %eax
               	testq	%rax, %rax
               	je	<addr>
               	addq	$0x38, %rsp
               	retq
               	movq	<rip>, %r9 # <addr>
               	cmpq	%r9, %rcx
               	jb	<addr>
               	movq	%rcx, %rax
               	xorl	%edx, %edx
               	divq	%r9
               	movq	%rdx, %rcx
               	movq	%rcx, %rdx
               	movq	%r10, %rax
               	divq	%r9
               	imulq	%r9, %rax
               	movq	%r10, %rcx
               	subq	%rax, %rcx
               	cmpq	$0x7, %rcx
               	jne	<addr>
               	testq	%rdi, %rdi
               	je	<addr>
               	movq	%rdi, %rax
               	addq	$0x38, %rsp
               	retq
               	movl	$0x3, %ecx
               	movl	$0x1, %r11d
               	movabsq	$-0x7fffffffffffffff, %r10 # imm = 0x8000000000000001
               	movq	%rsi, %rdx
               	shrq	%rdx
               	movq	%r8, %r9
               	shrq	%r9
               	movq	%r9, 0x28(%rsp)
               	movq	%rsi, %rax
               	shlq	$0x3f, %rax
               	movq	%rax, %r9
               	movq	0x28(%rsp), %rax
               	orq	%r9, %rax
               	movq	%rdx, -0x20(%rsp)
               	divq	%r10
               	movq	%rax, %rdi
               	movq	-0x20(%rsp), %rdx
               	testq	%rdi, %rdi
               	setne	%al
               	movzbq	%al, %rax
               	subq	%rax, %rdi
               	movq	%rdx, -0x20(%rsp)
               	movq	%rdi, %rax
               	mulq	%rcx
               	movq	%rdx, %r9
               	movq	-0x20(%rsp), %rdx
               	movq	%rdi, %rax
               	imulq	%rcx, %rax
               	addq	%rdi, %r9
               	movq	%r10, 0x10(%rsp)
               	cmpq	%rax, %r8
               	setb	%r10b
               	movzbq	%r10b, %r10
               	movq	%r10, 0x20(%rsp)
               	movq	%r8, %r10
               	subq	%rax, %r10
               	movq	%r10, 0x18(%rsp)
               	movq	%rsi, %rax
               	subq	%r9, %rax
               	subq	0x20(%rsp), %rax
               	cmpq	$0x1, %rax
               	setb	%r9b
               	movzbq	%r9b, %r9
               	cmpq	$0x1, %rax
               	sete	%al
               	movzbq	%al, %rax
               	movq	0x18(%rsp), %r10
               	cmpq	$0x3, %r10
               	setb	%r10b
               	movzbq	%r10b, %r10
               	movq	%r10, 0x20(%rsp)
               	andq	0x20(%rsp), %rax
               	orq	%rax, %r9
               	xorq	$0x1, %r9
               	leaq	(%rdi,%r9), %rax
               	movq	0x10(%rsp), %r10
               	movq	%r10, 0x8(%rsp)
               	movabsq	$-0x7766554433221103, %r10 # imm = 0x8899AABBCCDDEEFD
               	cmpq	%r10, %rax
               	movq	0x8(%rsp), %r10
               	jne	<addr>
               	xorl	%eax, %eax
               	testq	%rax, %rax
               	je	<addr>
               	addq	$0x38, %rsp
               	retq
               	movq	%rsi, %rax
               	shlq	$0x3f, %rax
               	movq	%rax, %r9
               	movq	0x28(%rsp), %rax
               	orq	%r9, %rax
               	divq	%r10
               	movq	%rax, %rdi
               	testq	%rdi, %rdi
               	setne	%al
               	movzbq	%al, %rax
               	subq	%rax, %rdi
               	movq	%rdi, %rax
               	mulq	%rcx
               	movq	%rdi, %rax
               	imulq	%rcx, %rax
               	addq	%rdx, %rdi
               	cmpq	%rax, %r8
               	setb	%r9b
               	movzbq	%r9b, %r9
               	movq	%r8, %rdx
               	subq	%rax, %rdx
               	movq	%rsi, %rax
               	subq	%rdi, %rax
               	subq	%r9, %rax
               	cmpq	$0x1, %rax
               	setb	%dil
               	movzbq	%dil, %rdi
               	cmpq	$0x1, %rax
               	sete	%r9b
               	movzbq	%r9b, %r9
               	cmpq	$0x3, %rdx
               	setb	%r10b
               	movzbq	%r10b, %r10
               	andl	%r10d, %r9d
               	orl	%r9d, %edi
               	xorl	$0x1, %edi
               	negl	%edi
               	movq	%rcx, %r9
               	andq	%rdi, %r9
               	andq	%r11, %rdi
               	cmpq	%r9, %rdx
               	setb	%r10b
               	movzbq	%r10b, %r10
               	subq	%r9, %rdx
               	subq	%rdi, %rax
               	subq	%r10, %rax
               	movabsq	$0x664421ffddbb9980, %r9 # imm = 0x664421FFDDBB9980
               	cmpq	%r9, %rdx
               	jne	<addr>
               	testq	%rax, %rax
               	je	<addr>
               	movl	$0x4, %eax
               	testq	%rax, %rax
               	je	<addr>
               	addq	$0x38, %rsp
               	retq
               	movq	<rip>, %r10 # <addr>
               	movabsq	$-0x7fffffffffffffff, %rdi # imm = 0x8000000000000001
               	xorl	%r9d, %r9d
               	movq	%r10, %rax
               	shrq	%rax
               	movq	%r9, %rdx
               	divq	%rdi
               	movq	%rax, %rdi
               	testq	%rdi, %rdi
               	setne	%al
               	movzbq	%al, %rax
               	subq	%rax, %rdi
               	movq	%rdi, %rax
               	mulq	%rcx
               	movq	%rdi, %rax
               	imulq	%rcx, %rax
               	addq	%rdi, %rdx
               	movq	%r11, 0x10(%rsp)
               	cmpq	%rax, %r10
               	setb	%r11b
               	movzbq	%r11b, %r11
               	movq	%r11, 0x28(%rsp)
               	subq	%rax, %r10
               	movq	%rdx, %rax
               	negq	%rax
               	subq	0x28(%rsp), %rax
               	cmpq	$0x1, %rax
               	setb	%dl
               	movzbq	%dl, %rdx
               	cmpq	$0x1, %rax
               	sete	%al
               	movzbq	%al, %rax
               	cmpq	$0x3, %r10
               	setb	%r10b
               	movzbq	%r10b, %r10
               	andq	%r10, %rax
               	orq	%rax, %rdx
               	xorq	$0x1, %rdx
               	leaq	(%rdi,%rdx), %rax
               	movq	0x10(%rsp), %r11
               	testq	%rax, %rax
               	jne	<addr>
               	testq	%r9, %r9
               	je	<addr>
               	movq	%r9, %rax
               	addq	$0x38, %rsp
               	retq
               	movq	<rip>, %rdi # <addr>
               	movabsq	$-0x7fffffffffffffff, %r9 # imm = 0x8000000000000001
               	xorl	%edx, %edx
               	movq	%rdi, %rax
               	shrq	%rax
               	divq	%r9
               	movq	%rax, %r9
               	testq	%r9, %r9
               	setne	%al
               	movzbq	%al, %rax
               	subq	%rax, %r9
               	movq	%r9, %rax
               	mulq	%rcx
               	movq	%r9, %rax
               	imulq	%rcx, %rax
               	addq	%r9, %rdx
               	cmpq	%rax, %rdi
               	setb	%r9b
               	movzbq	%r9b, %r9
               	subq	%rax, %rdi
               	movq	%rdx, %rax
               	negq	%rax
               	subq	%r9, %rax
               	cmpq	$0x1, %rax
               	setb	%dl
               	movzbq	%dl, %rdx
               	cmpq	$0x1, %rax
               	sete	%r9b
               	movzbq	%r9b, %r9
               	cmpq	$0x3, %rdi
               	setb	%r10b
               	movzbq	%r10b, %r10
               	andl	%r10d, %r9d
               	orl	%r9d, %edx
               	xorl	$0x1, %edx
               	negl	%edx
               	movq	%rcx, %r9
               	andq	%rdx, %r9
               	andq	%r11, %rdx
               	cmpq	%r9, %rdi
               	setb	%r10b
               	movzbq	%r10b, %r10
               	subq	%r9, %rdi
               	subq	%rdx, %rax
               	subq	%r10, %rax
               	movq	<rip>, %rdx # <addr>
               	cmpq	%rdx, %rdi
               	jne	<addr>
               	testq	%rax, %rax
               	je	<addr>
               	movl	$0x6, %eax
               	testq	%rax, %rax
               	je	<addr>
               	addq	$0x38, %rsp
               	retq
               	movq	<rip>, %r9 # <addr>
               	testq	%rsi, %rsi
               	je	<addr>
               	xorl	%edi, %edi
               	cmpq	%r9, %rsi
               	jb	<addr>
               	movq	%rsi, %rax
               	xorl	%edx, %edx
               	divq	%r9
               	movq	%rax, %rdi
               	movq	%rdi, %rax
               	imulq	%r9, %rax
               	movq	%rsi, %rdx
               	subq	%rax, %rdx
               	movq	%r8, %rax
               	divq	%r9
               	movq	<rip>, %r9 # <addr>
               	movq	%rax, %r10
               	imulq	%r9, %r10
               	mulq	%r9
               	imulq	%r9, %rdi
               	leaq	(%rdx,%rdi), %r9
               	movq	<rip>, %rdi # <addr>
               	testq	%rsi, %rsi
               	je	<addr>
               	cmpq	%rdi, %rsi
               	jb	<addr>
               	movq	%rsi, %rax
               	xorl	%edx, %edx
               	divq	%rdi
               	movq	%r8, %rax
               	divq	%rdi
               	imulq	%rdi, %rax
               	movq	%r8, %rdx
               	subq	%rax, %rdx
               	leaq	(%r10,%rdx), %rax
               	cmpq	%r10, %rax
               	setb	%dl
               	movzbq	%dl, %rdx
               	addq	%r9, %rdx
               	xorq	%r8, %rax
               	xorq	%rsi, %rdx
               	orq	%rdx, %rax
               	testq	%rax, %rax
               	je	<addr>
               	movl	$0xd, %eax
               	addq	$0x38, %rsp
               	retq
               	movq	<rip>, %r9 # <addr>
               	testq	%rsi, %rsi
               	je	<addr>
               	xorl	%edi, %edi
               	cmpq	%r9, %rsi
               	jb	<addr>
               	movq	%rsi, %rax
               	xorl	%edx, %edx
               	divq	%r9
               	movq	%rax, %rdi
               	movq	%rdi, %rax
               	imulq	%r9, %rax
               	subq	%rax, %rsi
               	movq	%rsi, %rdx
               	movq	%r8, %rax
               	divq	%r9
               	movq	%rax, %rsi
               	movabsq	$-0x7fffffffffffffff, %r8 # imm = 0x8000000000000001
               	movq	%rdi, %rdx
               	shrq	%rdx
               	movq	%rsi, %rax
               	shrq	%rax
               	movq	%rdi, %r9
               	shlq	$0x3f, %r9
               	orq	%r9, %rax
               	divq	%r8
               	movq	%rax, %r8
               	testq	%r8, %r8
               	setne	%al
               	movzbq	%al, %rax
               	subq	%rax, %r8
               	movq	%r8, %rax
               	mulq	%rcx
               	movq	%r8, %rax
               	imulq	%rcx, %rax
               	addq	%r8, %rdx
               	cmpq	%rax, %rsi
               	setb	%r8b
               	movzbq	%r8b, %r8
               	subq	%rax, %rsi
               	subq	%rdx, %rdi
               	subq	%r8, %rdi
               	cmpq	$0x1, %rdi
               	setb	%al
               	movzbq	%al, %rax
               	cmpq	$0x1, %rdi
               	sete	%dl
               	movzbq	%dl, %rdx
               	cmpq	$0x3, %rsi
               	setb	%r8b
               	movzbq	%r8b, %r8
               	andl	%r8d, %edx
               	orl	%edx, %eax
               	xorl	$0x1, %eax
               	negl	%eax
               	andq	%rax, %rcx
               	andq	%r11, %rax
               	cmpq	%rcx, %rsi
               	setb	%dl
               	movzbq	%dl, %rdx
               	subq	%rcx, %rsi
               	subq	%rax, %rdi
               	subq	%rdx, %rdi
               	movabsq	$-0x4292c96669d3a3d8, %r11 # imm = 0xBD6D3699962C5C28
               	movq	%rsi, %rax
               	cmpq	%r11, %rsi
               	jne	<addr>
               	testq	%rdi, %rdi
               	je	<addr>
               	movl	$0xf, %eax
               	testq	%rax, %rax
               	je	<addr>
               	addq	$0x38, %rsp
               	retq
               	xorl	%eax, %eax
               	addq	$0x38, %rsp
               	retq
               	xorl	%eax, %eax
               	jmp	<addr>
               	movq	%r8, %rax
               	xorl	%edx, %edx
               	divq	%r9
               	movq	%rax, %rsi
               	xorl	%edi, %edi
               	jmp	<addr>
               	movq	%rsi, %rdx
               	jmp	<addr>
               	movq	%r8, %rax
               	xorl	%edx, %edx
               	divq	%rdi
               	jmp	<addr>
               	movq	%rsi, %rdx
               	jmp	<addr>
               	movq	%r8, %rax
               	xorl	%edx, %edx
               	divq	%r9
               	xorl	%edx, %edx
               	movq	%rdx, %rdi
               	jmp	<addr>
               	xorl	%eax, %eax
               	jmp	<addr>
               	movl	$0x5, %r9d
               	jmp	<addr>
               	xorl	%eax, %eax
               	jmp	<addr>
               	movq	%rcx, %rax
               	jmp	<addr>
               	movl	$0x2, %edi
               	jmp	<addr>
               	movq	%rdi, %rax
               	jmp	<addr>
               	movq	%rcx, %rdx
               	movq	%rdi, %r11
               	jmp	<addr>
