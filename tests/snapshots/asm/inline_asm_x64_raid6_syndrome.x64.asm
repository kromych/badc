
inline_asm_x64_raid6_syndrome.x64:	file format elf64-x86-64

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
               	pushq	%rbp
               	pushq	%rbx
               	movl	$0xc3, %esi
               	movl	$0x3039, %ecx           # imm = 0x3039
               	xorl	%r8d, %r8d
               	leaq	<rip>, %r9 # <addr>
               	xorl	%eax, %eax
               	movq	%r8, %rdx
               	shlq	$0x8, %rdx
               	addq	%r9, %rdx
               	imull	$0x41c64e6d, %ecx, %ecx # imm = 0x41C64E6D
               	addl	$0x3039, %ecx           # imm = 0x3039
               	movl	%ecx, %edi
               	shrq	$0x10, %rdi
               	movb	%dil, (%rdx,%rax)
               	imull	$0x41c64e6d, %ecx, %ecx # imm = 0x41C64E6D
               	addl	$0x3039, %ecx           # imm = 0x3039
               	movl	%ecx, %edi
               	shrq	$0x10, %rdi
               	movb	%dil, 0x1(%rdx,%rax)
               	imull	$0x41c64e6d, %ecx, %ecx # imm = 0x41C64E6D
               	addl	$0x3039, %ecx           # imm = 0x3039
               	movl	%ecx, %edi
               	shrq	$0x10, %rdi
               	movb	%dil, 0x2(%rdx,%rax)
               	imull	$0x41c64e6d, %ecx, %ecx # imm = 0x41C64E6D
               	addl	$0x3039, %ecx           # imm = 0x3039
               	movl	%ecx, %edi
               	shrq	$0x10, %rdi
               	movb	%dil, 0x3(%rdx,%rax)
               	addq	$0x4, %rax
               	cmpl	$0x100, %eax            # imm = 0x100
               	jb	<addr>
               	incq	%r8
               	cmpl	$0x4, %r8d
               	jl	<addr>
               	xorl	%eax, %eax
               	leaq	<rip>, %rdx # <addr>
               	imull	$0x41c64e6d, %ecx, %ecx # imm = 0x41C64E6D
               	addl	$0x3039, %ecx           # imm = 0x3039
               	movl	%ecx, %edi
               	shrq	$0x10, %rdi
               	movb	%dil, (%rdx,%rax)
               	imull	$0x41c64e6d, %ecx, %ecx # imm = 0x41C64E6D
               	addl	$0x3039, %ecx           # imm = 0x3039
               	movl	%ecx, %edi
               	shrq	$0x10, %rdi
               	movb	%dil, 0x1(%rdx,%rax)
               	imull	$0x41c64e6d, %ecx, %ecx # imm = 0x41C64E6D
               	addl	$0x3039, %ecx           # imm = 0x3039
               	movl	%ecx, %edi
               	shrq	$0x10, %rdi
               	movb	%dil, 0x2(%rdx,%rax)
               	imull	$0x41c64e6d, %ecx, %ecx # imm = 0x41C64E6D
               	addl	$0x3039, %ecx           # imm = 0x3039
               	movl	%ecx, %edi
               	shrq	$0x10, %rdi
               	movb	%dil, 0x3(%rdx,%rax)
               	addq	$0x4, %rax
               	cmpl	$0x100, %eax            # imm = 0x100
               	jb	<addr>
               	leaq	<rip>, %rcx # <addr>
               	xorl	%eax, %eax
               	vpbroadcastd	<rip>, %ymm0 # <addr>
               	leaq	(%rcx,%rax), %rdx
               	vmovups	%ymm0, (%rdx)
               	addq	$0x20, %rax
               	cmpq	$0x40, %rax
               	jne	<addr>
               	vzeroupper
               	xorl	%edi, %edi
               	movb	%dil, <rip> # <addr>
               	movb	%dil, <rip> # <addr>
               	movb	$-0x3d, <rip> # <addr>
               	movl	$0x10, %ecx
               	movq	%rdi, %rdx
               	movq	%rsi, %rax
               	movq	%rdx, %r8
               	xorq	%rax, %r8
               	testb	$0x1, %cl
               	cmovneq	%r8, %rdx
               	movl	%eax, %r8d
               	shll	%r8d
               	movl	$0x1d, %r9d
               	testb	$-0x80, %al
               	cmoveq	%rdi, %r9
               	xorl	%r9d, %r8d
               	movq	%r8, %rax
               	andq	$0xff, %rax
               	shrq	%rcx
               	testq	%rcx, %rcx
               	jne	<addr>
               	movb	%dl, <rip> # <addr>
               	movb	$-0x65, <rip> # <addr>
               	movl	$0x20, %ecx
               	xorl	%edi, %edi
               	movq	%rdi, %rdx
               	movq	%rsi, %rax
               	movq	%rdx, %r8
               	xorq	%rax, %r8
               	testb	$0x1, %cl
               	cmovneq	%r8, %rdx
               	movl	%eax, %r8d
               	shll	%r8d
               	movl	$0x1d, %r9d
               	testb	$-0x80, %al
               	cmoveq	%rdi, %r9
               	xorl	%r9d, %r8d
               	movq	%r8, %rax
               	andq	$0xff, %rax
               	shrq	%rcx
               	testq	%rcx, %rcx
               	jne	<addr>
               	movb	%dl, <rip> # <addr>
               	movb	$0x58, <rip> # <addr>
               	movl	$0x30, %ecx
               	xorl	%edi, %edi
               	movq	%rdi, %rdx
               	movq	%rsi, %rax
               	movq	%rdx, %r8
               	xorq	%rax, %r8
               	testb	$0x1, %cl
               	cmovneq	%r8, %rdx
               	movl	%eax, %r8d
               	shll	%r8d
               	movl	$0x1d, %r9d
               	testb	$-0x80, %al
               	cmoveq	%rdi, %r9
               	xorl	%r9d, %r8d
               	movq	%r8, %rax
               	andq	$0xff, %rax
               	shrq	%rcx
               	testq	%rcx, %rcx
               	jne	<addr>
               	movb	%dl, <rip> # <addr>
               	movb	$0x2b, <rip> # <addr>
               	movl	$0x40, %ecx
               	xorl	%edi, %edi
               	movq	%rdi, %rdx
               	movq	%rsi, %rax
               	movq	%rdx, %r8
               	xorq	%rax, %r8
               	testb	$0x1, %cl
               	cmovneq	%r8, %rdx
               	movl	%eax, %r8d
               	shll	%r8d
               	movl	$0x1d, %r9d
               	testb	$-0x80, %al
               	cmoveq	%rdi, %r9
               	xorl	%r9d, %r8d
               	movq	%r8, %rax
               	andq	$0xff, %rax
               	shrq	%rcx
               	testq	%rcx, %rcx
               	jne	<addr>
               	movb	%dl, <rip> # <addr>
               	movb	$-0x18, <rip> # <addr>
               	movl	$0x50, %ecx
               	xorl	%edi, %edi
               	movq	%rdi, %rdx
               	movq	%rsi, %rax
               	movq	%rdx, %r8
               	xorq	%rax, %r8
               	testb	$0x1, %cl
               	cmovneq	%r8, %rdx
               	movl	%eax, %r8d
               	shll	%r8d
               	movl	$0x1d, %r9d
               	testb	$-0x80, %al
               	cmoveq	%rdi, %r9
               	xorl	%r9d, %r8d
               	movq	%r8, %rax
               	andq	$0xff, %rax
               	shrq	%rcx
               	testq	%rcx, %rcx
               	jne	<addr>
               	movb	%dl, <rip> # <addr>
               	movb	$-0x50, <rip> # <addr>
               	movl	$0x60, %ecx
               	xorl	%edi, %edi
               	movq	%rdi, %rdx
               	movq	%rsi, %rax
               	movq	%rdx, %r8
               	xorq	%rax, %r8
               	testb	$0x1, %cl
               	cmovneq	%r8, %rdx
               	movl	%eax, %r8d
               	shll	%r8d
               	movl	$0x1d, %r9d
               	testb	$-0x80, %al
               	cmoveq	%rdi, %r9
               	xorl	%r9d, %r8d
               	movq	%r8, %rax
               	andq	$0xff, %rax
               	shrq	%rcx
               	testq	%rcx, %rcx
               	jne	<addr>
               	movb	%dl, <rip> # <addr>
               	movb	$0x73, <rip> # <addr>
               	movl	$0x70, %ecx
               	xorl	%edi, %edi
               	movq	%rdi, %rdx
               	movq	%rsi, %rax
               	movq	%rdx, %r8
               	xorq	%rax, %r8
               	testb	$0x1, %cl
               	cmovneq	%r8, %rdx
               	movl	%eax, %r8d
               	shll	%r8d
               	movl	$0x1d, %r9d
               	testb	$-0x80, %al
               	cmoveq	%rdi, %r9
               	xorl	%r9d, %r8d
               	movq	%r8, %rax
               	andq	$0xff, %rax
               	shrq	%rcx
               	testq	%rcx, %rcx
               	jne	<addr>
               	movb	%dl, <rip> # <addr>
               	movl	$0x8, %ecx
               	xorl	%edi, %edi
               	movq	%rdi, %rdx
               	movq	%rsi, %rax
               	movq	%rdx, %r8
               	xorq	%rax, %r8
               	testb	$0x1, %cl
               	cmovneq	%r8, %rdx
               	movl	%eax, %r8d
               	shll	%r8d
               	movl	$0x1d, %r9d
               	testb	$-0x80, %al
               	cmoveq	%rdi, %r9
               	xorl	%r9d, %r8d
               	movq	%r8, %rax
               	andq	$0xff, %rax
               	shrq	%rcx
               	testq	%rcx, %rcx
               	jne	<addr>
               	movb	%dl, <rip> # <addr>
               	movl	$0x80, %ecx
               	xorl	%edi, %edi
               	movq	%rdi, %rdx
               	movq	%rsi, %rax
               	movq	%rdx, %r8
               	xorq	%rax, %r8
               	testb	$0x1, %cl
               	cmovneq	%r8, %rdx
               	movl	%eax, %r8d
               	shll	%r8d
               	movl	$0x1d, %r9d
               	testb	$-0x80, %al
               	cmoveq	%rdi, %r9
               	xorl	%r9d, %r8d
               	movq	%r8, %rax
               	andq	$0xff, %rax
               	shrq	%rcx
               	testq	%rcx, %rcx
               	jne	<addr>
               	movb	%dl, <rip> # <addr>
               	movl	$0x9, %ecx
               	xorl	%edi, %edi
               	movq	%rdi, %rdx
               	movq	%rsi, %rax
               	movq	%rdx, %r8
               	xorq	%rax, %r8
               	testb	$0x1, %cl
               	cmovneq	%r8, %rdx
               	movl	%eax, %r8d
               	shll	%r8d
               	movl	$0x1d, %r9d
               	testb	$-0x80, %al
               	cmoveq	%rdi, %r9
               	xorl	%r9d, %r8d
               	movq	%r8, %rax
               	andq	$0xff, %rax
               	shrq	%rcx
               	testq	%rcx, %rcx
               	jne	<addr>
               	movb	%dl, <rip> # <addr>
               	movl	$0x90, %ecx
               	xorl	%edi, %edi
               	movq	%rdi, %rdx
               	movq	%rsi, %rax
               	movq	%rdx, %r8
               	xorq	%rax, %r8
               	testb	$0x1, %cl
               	cmovneq	%r8, %rdx
               	movl	%eax, %r8d
               	shll	%r8d
               	movl	$0x1d, %r9d
               	testb	$-0x80, %al
               	cmoveq	%rdi, %r9
               	xorl	%r9d, %r8d
               	movq	%r8, %rax
               	andq	$0xff, %rax
               	shrq	%rcx
               	testq	%rcx, %rcx
               	jne	<addr>
               	movb	%dl, <rip> # <addr>
               	movl	$0xa, %ecx
               	xorl	%edi, %edi
               	movq	%rdi, %rdx
               	movq	%rsi, %rax
               	movq	%rdx, %r8
               	xorq	%rax, %r8
               	testb	$0x1, %cl
               	cmovneq	%r8, %rdx
               	movl	%eax, %r8d
               	shll	%r8d
               	movl	$0x1d, %r9d
               	testb	$-0x80, %al
               	cmoveq	%rdi, %r9
               	xorl	%r9d, %r8d
               	movq	%r8, %rax
               	andq	$0xff, %rax
               	shrq	%rcx
               	testq	%rcx, %rcx
               	jne	<addr>
               	movb	%dl, <rip> # <addr>
               	movl	$0xa0, %ecx
               	xorl	%edi, %edi
               	movq	%rdi, %rdx
               	movq	%rsi, %rax
               	movq	%rdx, %r8
               	xorq	%rax, %r8
               	testb	$0x1, %cl
               	cmovneq	%r8, %rdx
               	movl	%eax, %r8d
               	shll	%r8d
               	movl	$0x1d, %r9d
               	testb	$-0x80, %al
               	cmoveq	%rdi, %r9
               	xorl	%r9d, %r8d
               	movq	%r8, %rax
               	andq	$0xff, %rax
               	shrq	%rcx
               	testq	%rcx, %rcx
               	jne	<addr>
               	movb	%dl, <rip> # <addr>
               	movl	$0xb, %ecx
               	xorl	%edi, %edi
               	movq	%rdi, %rdx
               	movq	%rsi, %rax
               	movq	%rdx, %r8
               	xorq	%rax, %r8
               	testb	$0x1, %cl
               	cmovneq	%r8, %rdx
               	movl	%eax, %r8d
               	shll	%r8d
               	movl	$0x1d, %r9d
               	testb	$-0x80, %al
               	cmoveq	%rdi, %r9
               	xorl	%r9d, %r8d
               	movq	%r8, %rax
               	andq	$0xff, %rax
               	shrq	%rcx
               	testq	%rcx, %rcx
               	jne	<addr>
               	movb	%dl, <rip> # <addr>
               	movl	$0xb0, %ecx
               	xorl	%edi, %edi
               	movq	%rdi, %rdx
               	movq	%rsi, %rax
               	movq	%rdx, %r8
               	xorq	%rax, %r8
               	testb	$0x1, %cl
               	cmovneq	%r8, %rdx
               	movl	%eax, %r8d
               	shll	%r8d
               	movl	$0x1d, %r9d
               	testb	$-0x80, %al
               	cmoveq	%rdi, %r9
               	xorl	%r9d, %r8d
               	movq	%r8, %rax
               	andq	$0xff, %rax
               	shrq	%rcx
               	testq	%rcx, %rcx
               	jne	<addr>
               	movb	%dl, <rip> # <addr>
               	movl	$0xc, %ecx
               	xorl	%edi, %edi
               	movq	%rdi, %rdx
               	movq	%rsi, %rax
               	movq	%rdx, %r8
               	xorq	%rax, %r8
               	testb	$0x1, %cl
               	cmovneq	%r8, %rdx
               	movl	%eax, %r8d
               	shll	%r8d
               	movl	$0x1d, %r9d
               	testb	$-0x80, %al
               	cmoveq	%rdi, %r9
               	xorl	%r9d, %r8d
               	movq	%r8, %rax
               	andq	$0xff, %rax
               	shrq	%rcx
               	testq	%rcx, %rcx
               	jne	<addr>
               	movb	%dl, <rip> # <addr>
               	movl	$0xc0, %ecx
               	xorl	%edi, %edi
               	movq	%rdi, %rdx
               	movq	%rsi, %rax
               	movq	%rdx, %r8
               	xorq	%rax, %r8
               	testb	$0x1, %cl
               	cmovneq	%r8, %rdx
               	movl	%eax, %r8d
               	shll	%r8d
               	movl	$0x1d, %r9d
               	testb	$-0x80, %al
               	cmoveq	%rdi, %r9
               	xorl	%r9d, %r8d
               	movq	%r8, %rax
               	andq	$0xff, %rax
               	shrq	%rcx
               	testq	%rcx, %rcx
               	jne	<addr>
               	movb	%dl, <rip> # <addr>
               	movl	$0xd, %ecx
               	xorl	%edi, %edi
               	movq	%rdi, %rdx
               	movq	%rsi, %rax
               	movq	%rdx, %r8
               	xorq	%rax, %r8
               	testb	$0x1, %cl
               	cmovneq	%r8, %rdx
               	movl	%eax, %r8d
               	shll	%r8d
               	movl	$0x1d, %r9d
               	testb	$-0x80, %al
               	cmoveq	%rdi, %r9
               	xorl	%r9d, %r8d
               	movq	%r8, %rax
               	andq	$0xff, %rax
               	shrq	%rcx
               	testq	%rcx, %rcx
               	jne	<addr>
               	movb	%dl, <rip> # <addr>
               	movl	$0xd0, %ecx
               	xorl	%edi, %edi
               	movq	%rdi, %rdx
               	movq	%rsi, %rax
               	movq	%rdx, %r8
               	xorq	%rax, %r8
               	testb	$0x1, %cl
               	cmovneq	%r8, %rdx
               	movl	%eax, %r8d
               	shll	%r8d
               	movl	$0x1d, %r9d
               	testb	$-0x80, %al
               	cmoveq	%rdi, %r9
               	xorl	%r9d, %r8d
               	movq	%r8, %rax
               	andq	$0xff, %rax
               	shrq	%rcx
               	testq	%rcx, %rcx
               	jne	<addr>
               	movb	%dl, <rip> # <addr>
               	movl	$0xe, %ecx
               	xorl	%edi, %edi
               	movq	%rdi, %rdx
               	movq	%rsi, %rax
               	movq	%rdx, %r8
               	xorq	%rax, %r8
               	testb	$0x1, %cl
               	cmovneq	%r8, %rdx
               	movl	%eax, %r8d
               	shll	%r8d
               	movl	$0x1d, %r9d
               	testb	$-0x80, %al
               	cmoveq	%rdi, %r9
               	xorl	%r9d, %r8d
               	movq	%r8, %rax
               	andq	$0xff, %rax
               	shrq	%rcx
               	testq	%rcx, %rcx
               	jne	<addr>
               	movb	%dl, <rip> # <addr>
               	movl	$0xe0, %ecx
               	xorl	%edi, %edi
               	movq	%rdi, %rdx
               	movq	%rsi, %rax
               	movq	%rdx, %r8
               	xorq	%rax, %r8
               	testb	$0x1, %cl
               	cmovneq	%r8, %rdx
               	movl	%eax, %r8d
               	shll	%r8d
               	movl	$0x1d, %r9d
               	testb	$-0x80, %al
               	cmoveq	%rdi, %r9
               	xorl	%r9d, %r8d
               	movq	%r8, %rax
               	andq	$0xff, %rax
               	shrq	%rcx
               	testq	%rcx, %rcx
               	jne	<addr>
               	movb	%dl, <rip> # <addr>
               	movl	$0xf, %ecx
               	xorl	%edi, %edi
               	movq	%rdi, %rdx
               	movq	%rsi, %rax
               	movq	%rdx, %r8
               	xorq	%rax, %r8
               	testb	$0x1, %cl
               	cmovneq	%r8, %rdx
               	movl	%eax, %r8d
               	shll	%r8d
               	movl	$0x1d, %r9d
               	testb	$-0x80, %al
               	cmoveq	%rdi, %r9
               	xorl	%r9d, %r8d
               	movq	%r8, %rax
               	andq	$0xff, %rax
               	shrq	%rcx
               	testq	%rcx, %rcx
               	jne	<addr>
               	movb	%dl, <rip> # <addr>
               	movl	$0xf0, %eax
               	xorl	%edx, %edx
               	movq	%rdx, %rcx
               	movq	%rcx, %rdi
               	xorq	%rsi, %rdi
               	testb	$0x1, %al
               	cmovneq	%rdi, %rcx
               	movl	%esi, %edi
               	shll	%edi
               	movl	$0x1d, %r8d
               	testb	$-0x80, %sil
               	cmoveq	%rdx, %r8
               	xorl	%r8d, %edi
               	movq	%rdi, %rsi
               	andq	$0xff, %rsi
               	shrq	%rax
               	testq	%rax, %rax
               	jne	<addr>
               	movb	%cl, <rip> # <addr>
               	leaq	<rip>, %r10 # <addr>
               	leaq	<rip>, %r11 # <addr>
               	leaq	<rip>, %rsi # <addr>
               	xorl	%r8d, %r8d
               	movq	%r8, %rax
               	movzbq	0x300(%rsi,%rax), %rdx
               	movzbq	0x200(%rsi,%rax), %r9
               	movl	%edx, %edi
               	xorl	%r9d, %edi
               	movl	%edx, %ecx
               	shll	%ecx
               	movl	$0x1d, %ebx
               	xorl	%ebp, %ebp
               	testb	$-0x80, %dl
               	cmoveq	%rbp, %rbx
               	xorl	%ebx, %ecx
               	andl	$0xff, %ecx
               	xorl	%r9d, %ecx
               	movzbq	0x100(%rsi,%rax), %r9
               	xorl	%r9d, %edi
               	movl	%ecx, %edx
               	shll	%edx
               	movl	$0x1d, %ebx
               	testb	$-0x80, %cl
               	cmoveq	%rbp, %rbx
               	xorl	%ebx, %edx
               	andl	$0xff, %edx
               	xorl	%r9d, %edx
               	movzbq	(%rsi,%rax), %r9
               	xorl	%r9d, %edi
               	movl	%edx, %ecx
               	shll	%ecx
               	movl	$0x1d, %ebx
               	testb	$-0x80, %dl
               	cmoveq	%r8, %rbx
               	xorl	%ebx, %ecx
               	andl	$0xff, %ecx
               	xorl	%r9d, %ecx
               	movb	%dil, (%r10,%rax)
               	movb	%cl, (%r11,%rax)
               	incq	%rax
               	cmpl	$0x100, %eax            # imm = 0x100
               	jb	<addr>
               	xorl	%eax, %eax
               	xorl	%ecx, %ecx
               	cpuid
               	cmpl	$0x7, %eax
               	jae	<addr>
               	xorl	%r9d, %r9d
               	cmpl	$0x1, %r9d
               	jge	<addr>
               	xorl	%eax, %eax
               	popq	%rbx
               	popq	%rbp
               	retq
               	vmovdqa	<rip>, %ymm0 # <addr>
               	vpxor	%ymm3, %ymm3, %ymm3
               	prefetchnta	<rip> # <addr>
               	vmovdqa	<rip>, %ymm2 # <addr>
               	vmovdqa	%ymm2, %ymm4
               	vmovdqa	<rip>, %ymm6 # <addr>
               	prefetchnta	<rip> # <addr>
               	vpcmpgtb	%ymm4, %ymm3, %ymm5
               	vpaddb	%ymm4, %ymm4, %ymm4
               	vpand	%ymm0, %ymm5, %ymm5
               	vpxor	%ymm5, %ymm4, %ymm4
               	vpxor	%ymm6, %ymm2, %ymm2
               	vpxor	%ymm6, %ymm4, %ymm4
               	vmovdqa	<rip>, %ymm6 # <addr>
               	prefetchnta	<rip> # <addr>
               	vpcmpgtb	%ymm4, %ymm3, %ymm5
               	vpaddb	%ymm4, %ymm4, %ymm4
               	vpand	%ymm0, %ymm5, %ymm5
               	vpxor	%ymm5, %ymm4, %ymm4
               	vpxor	%ymm6, %ymm2, %ymm2
               	vpxor	%ymm6, %ymm4, %ymm4
               	vmovdqa	<rip>, %ymm6 # <addr>
               	vpcmpgtb	%ymm4, %ymm3, %ymm5
               	vpaddb	%ymm4, %ymm4, %ymm4
               	vpand	%ymm0, %ymm5, %ymm5
               	vpxor	%ymm5, %ymm4, %ymm4
               	vpxor	%ymm6, %ymm2, %ymm2
               	vpxor	%ymm6, %ymm4, %ymm4
               	vmovntdq	%ymm2, <rip> # <addr>
               	vmovntdq	%ymm4, <rip> # <addr>
               	prefetchnta	<rip> # <addr>
               	vmovdqa	<rip>, %ymm2 # <addr>
               	vmovdqa	%ymm2, %ymm4
               	vmovdqa	<rip>, %ymm6 # <addr>
               	prefetchnta	<rip> # <addr>
               	vpcmpgtb	%ymm4, %ymm3, %ymm5
               	vpaddb	%ymm4, %ymm4, %ymm4
               	vpand	%ymm0, %ymm5, %ymm5
               	vpxor	%ymm5, %ymm4, %ymm4
               	vpxor	%ymm6, %ymm2, %ymm2
               	vpxor	%ymm6, %ymm4, %ymm4
               	vmovdqa	<rip>, %ymm6 # <addr>
               	prefetchnta	<rip> # <addr>
               	vpcmpgtb	%ymm4, %ymm3, %ymm5
               	vpaddb	%ymm4, %ymm4, %ymm4
               	vpand	%ymm0, %ymm5, %ymm5
               	vpxor	%ymm5, %ymm4, %ymm4
               	vpxor	%ymm6, %ymm2, %ymm2
               	vpxor	%ymm6, %ymm4, %ymm4
               	vmovdqa	<rip>, %ymm6 # <addr>
               	vpcmpgtb	%ymm4, %ymm3, %ymm5
               	vpaddb	%ymm4, %ymm4, %ymm4
               	vpand	%ymm0, %ymm5, %ymm5
               	vpxor	%ymm5, %ymm4, %ymm4
               	vpxor	%ymm6, %ymm2, %ymm2
               	vpxor	%ymm6, %ymm4, %ymm4
               	vmovntdq	%ymm2, <rip> # <addr>
               	vmovntdq	%ymm4, <rip> # <addr>
               	prefetchnta	<rip> # <addr>
               	vmovdqa	<rip>, %ymm2 # <addr>
               	vmovdqa	%ymm2, %ymm4
               	vmovdqa	<rip>, %ymm6 # <addr>
               	prefetchnta	<rip> # <addr>
               	vpcmpgtb	%ymm4, %ymm3, %ymm5
               	vpaddb	%ymm4, %ymm4, %ymm4
               	vpand	%ymm0, %ymm5, %ymm5
               	vpxor	%ymm5, %ymm4, %ymm4
               	vpxor	%ymm6, %ymm2, %ymm2
               	vpxor	%ymm6, %ymm4, %ymm4
               	vmovdqa	<rip>, %ymm6 # <addr>
               	prefetchnta	<rip> # <addr>
               	vpcmpgtb	%ymm4, %ymm3, %ymm5
               	vpaddb	%ymm4, %ymm4, %ymm4
               	vpand	%ymm0, %ymm5, %ymm5
               	vpxor	%ymm5, %ymm4, %ymm4
               	vpxor	%ymm6, %ymm2, %ymm2
               	vpxor	%ymm6, %ymm4, %ymm4
               	vmovdqa	<rip>, %ymm6 # <addr>
               	vpcmpgtb	%ymm4, %ymm3, %ymm5
               	vpaddb	%ymm4, %ymm4, %ymm4
               	vpand	%ymm0, %ymm5, %ymm5
               	vpxor	%ymm5, %ymm4, %ymm4
               	vpxor	%ymm6, %ymm2, %ymm2
               	vpxor	%ymm6, %ymm4, %ymm4
               	vmovntdq	%ymm2, <rip> # <addr>
               	vmovntdq	%ymm4, <rip> # <addr>
               	prefetchnta	<rip> # <addr>
               	vmovdqa	<rip>, %ymm2 # <addr>
               	vmovdqa	%ymm2, %ymm4
               	vmovdqa	<rip>, %ymm6 # <addr>
               	prefetchnta	<rip> # <addr>
               	vpcmpgtb	%ymm4, %ymm3, %ymm5
               	vpaddb	%ymm4, %ymm4, %ymm4
               	vpand	%ymm0, %ymm5, %ymm5
               	vpxor	%ymm5, %ymm4, %ymm4
               	vpxor	%ymm6, %ymm2, %ymm2
               	vpxor	%ymm6, %ymm4, %ymm4
               	vmovdqa	<rip>, %ymm6 # <addr>
               	prefetchnta	<rip> # <addr>
               	vpcmpgtb	%ymm4, %ymm3, %ymm5
               	vpaddb	%ymm4, %ymm4, %ymm4
               	vpand	%ymm0, %ymm5, %ymm5
               	vpxor	%ymm5, %ymm4, %ymm4
               	vpxor	%ymm6, %ymm2, %ymm2
               	vpxor	%ymm6, %ymm4, %ymm4
               	vmovdqa	<rip>, %ymm6 # <addr>
               	vpcmpgtb	%ymm4, %ymm3, %ymm5
               	vpaddb	%ymm4, %ymm4, %ymm4
               	vpand	%ymm0, %ymm5, %ymm5
               	vpxor	%ymm5, %ymm4, %ymm4
               	vpxor	%ymm6, %ymm2, %ymm2
               	vpxor	%ymm6, %ymm4, %ymm4
               	vmovntdq	%ymm2, <rip> # <addr>
               	vmovntdq	%ymm4, <rip> # <addr>
               	prefetchnta	<rip> # <addr>
               	vmovdqa	<rip>, %ymm2 # <addr>
               	vmovdqa	%ymm2, %ymm4
               	vmovdqa	<rip>, %ymm6 # <addr>
               	prefetchnta	<rip> # <addr>
               	vpcmpgtb	%ymm4, %ymm3, %ymm5
               	vpaddb	%ymm4, %ymm4, %ymm4
               	vpand	%ymm0, %ymm5, %ymm5
               	vpxor	%ymm5, %ymm4, %ymm4
               	vpxor	%ymm6, %ymm2, %ymm2
               	vpxor	%ymm6, %ymm4, %ymm4
               	vmovdqa	<rip>, %ymm6 # <addr>
               	prefetchnta	<rip> # <addr>
               	vpcmpgtb	%ymm4, %ymm3, %ymm5
               	vpaddb	%ymm4, %ymm4, %ymm4
               	vpand	%ymm0, %ymm5, %ymm5
               	vpxor	%ymm5, %ymm4, %ymm4
               	vpxor	%ymm6, %ymm2, %ymm2
               	vpxor	%ymm6, %ymm4, %ymm4
               	vmovdqa	<rip>, %ymm6 # <addr>
               	vpcmpgtb	%ymm4, %ymm3, %ymm5
               	vpaddb	%ymm4, %ymm4, %ymm4
               	vpand	%ymm0, %ymm5, %ymm5
               	vpxor	%ymm5, %ymm4, %ymm4
               	vpxor	%ymm6, %ymm2, %ymm2
               	vpxor	%ymm6, %ymm4, %ymm4
               	vmovntdq	%ymm2, <rip> # <addr>
               	vmovntdq	%ymm4, <rip> # <addr>
               	prefetchnta	<rip> # <addr>
               	vmovdqa	<rip>, %ymm2 # <addr>
               	vmovdqa	%ymm2, %ymm4
               	vmovdqa	<rip>, %ymm6 # <addr>
               	prefetchnta	<rip> # <addr>
               	vpcmpgtb	%ymm4, %ymm3, %ymm5
               	vpaddb	%ymm4, %ymm4, %ymm4
               	vpand	%ymm0, %ymm5, %ymm5
               	vpxor	%ymm5, %ymm4, %ymm4
               	vpxor	%ymm6, %ymm2, %ymm2
               	vpxor	%ymm6, %ymm4, %ymm4
               	vmovdqa	<rip>, %ymm6 # <addr>
               	prefetchnta	<rip> # <addr>
               	vpcmpgtb	%ymm4, %ymm3, %ymm5
               	vpaddb	%ymm4, %ymm4, %ymm4
               	vpand	%ymm0, %ymm5, %ymm5
               	vpxor	%ymm5, %ymm4, %ymm4
               	vpxor	%ymm6, %ymm2, %ymm2
               	vpxor	%ymm6, %ymm4, %ymm4
               	vmovdqa	<rip>, %ymm6 # <addr>
               	vpcmpgtb	%ymm4, %ymm3, %ymm5
               	vpaddb	%ymm4, %ymm4, %ymm4
               	vpand	%ymm0, %ymm5, %ymm5
               	vpxor	%ymm5, %ymm4, %ymm4
               	vpxor	%ymm6, %ymm2, %ymm2
               	vpxor	%ymm6, %ymm4, %ymm4
               	vmovntdq	%ymm2, <rip> # <addr>
               	vmovntdq	%ymm4, <rip> # <addr>
               	prefetchnta	<rip> # <addr>
               	vmovdqa	<rip>, %ymm2 # <addr>
               	vmovdqa	%ymm2, %ymm4
               	vmovdqa	<rip>, %ymm6 # <addr>
               	prefetchnta	<rip> # <addr>
               	vpcmpgtb	%ymm4, %ymm3, %ymm5
               	vpaddb	%ymm4, %ymm4, %ymm4
               	vpand	%ymm0, %ymm5, %ymm5
               	vpxor	%ymm5, %ymm4, %ymm4
               	vpxor	%ymm6, %ymm2, %ymm2
               	vpxor	%ymm6, %ymm4, %ymm4
               	vmovdqa	<rip>, %ymm6 # <addr>
               	prefetchnta	<rip> # <addr>
               	vpcmpgtb	%ymm4, %ymm3, %ymm5
               	vpaddb	%ymm4, %ymm4, %ymm4
               	vpand	%ymm0, %ymm5, %ymm5
               	vpxor	%ymm5, %ymm4, %ymm4
               	vpxor	%ymm6, %ymm2, %ymm2
               	vpxor	%ymm6, %ymm4, %ymm4
               	vmovdqa	<rip>, %ymm6 # <addr>
               	vpcmpgtb	%ymm4, %ymm3, %ymm5
               	vpaddb	%ymm4, %ymm4, %ymm4
               	vpand	%ymm0, %ymm5, %ymm5
               	vpxor	%ymm5, %ymm4, %ymm4
               	vpxor	%ymm6, %ymm2, %ymm2
               	vpxor	%ymm6, %ymm4, %ymm4
               	vmovntdq	%ymm2, <rip> # <addr>
               	vmovntdq	%ymm4, <rip> # <addr>
               	prefetchnta	<rip> # <addr>
               	vmovdqa	<rip>, %ymm2 # <addr>
               	vmovdqa	%ymm2, %ymm4
               	vmovdqa	<rip>, %ymm6 # <addr>
               	prefetchnta	<rip> # <addr>
               	vpcmpgtb	%ymm4, %ymm3, %ymm5
               	vpaddb	%ymm4, %ymm4, %ymm4
               	vpand	%ymm0, %ymm5, %ymm5
               	vpxor	%ymm5, %ymm4, %ymm4
               	vpxor	%ymm6, %ymm2, %ymm2
               	vpxor	%ymm6, %ymm4, %ymm4
               	vmovdqa	<rip>, %ymm6 # <addr>
               	prefetchnta	<rip> # <addr>
               	vpcmpgtb	%ymm4, %ymm3, %ymm5
               	vpaddb	%ymm4, %ymm4, %ymm4
               	vpand	%ymm0, %ymm5, %ymm5
               	vpxor	%ymm5, %ymm4, %ymm4
               	vpxor	%ymm6, %ymm2, %ymm2
               	vpxor	%ymm6, %ymm4, %ymm4
               	vmovdqa	<rip>, %ymm6 # <addr>
               	vpcmpgtb	%ymm4, %ymm3, %ymm5
               	vpaddb	%ymm4, %ymm4, %ymm4
               	vpand	%ymm0, %ymm5, %ymm5
               	vpxor	%ymm5, %ymm4, %ymm4
               	vpxor	%ymm6, %ymm2, %ymm2
               	vpxor	%ymm6, %ymm4, %ymm4
               	vmovntdq	%ymm2, <rip> # <addr>
               	vmovntdq	%ymm4, <rip> # <addr>
               	sfence
               	vzeroupper
               	leaq	<rip>, %rcx # <addr>
               	leaq	<rip>, %rdx # <addr>
               	xorl	%eax, %eax
               	movzbq	0x400(%rcx,%rax), %rsi
               	movzbq	(%rdx,%rax), %rdi
               	cmpl	%edi, %esi
               	jne	<addr>
               	incq	%rax
               	cmpl	$0x100, %eax            # imm = 0x100
               	jb	<addr>
               	leaq	<rip>, %rcx # <addr>
               	leaq	<rip>, %rdx # <addr>
               	xorl	%eax, %eax
               	movzbq	0x500(%rcx,%rax), %rsi
               	movzbq	(%rdx,%rax), %rdi
               	cmpl	%edi, %esi
               	jne	<addr>
               	incq	%rax
               	nopl	(%rax,%rax)
               	cmpl	$0x100, %eax            # imm = 0x100
               	jb	<addr>
               	vpbroadcastb	<rip>, %ymm7 # <addr>
               	vbroadcasti128	<rip>, %ymm4 # ymm4 = mem[0,1,0,1]
                                                # <addr>
               	vbroadcasti128	<rip>, %ymm5 # ymm5 = mem[0,1,0,1]
                                                # <addr>
               	vmovdqa	<rip>, %ymm1 # <addr>
               	vpsraw	$0x4, %ymm1, %ymm3
               	vpand	%ymm7, %ymm1, %ymm1
               	vpand	%ymm7, %ymm3, %ymm3
               	vpshufb	%ymm1, %ymm4, %ymm1
               	vpshufb	%ymm3, %ymm5, %ymm3
               	vpxor	%ymm1, %ymm3, %ymm3
               	vmovdqa	%ymm3, <rip> # <addr>
               	vmovdqa	<rip>, %ymm1 # <addr>
               	vpsraw	$0x4, %ymm1, %ymm3
               	vpand	%ymm7, %ymm1, %ymm1
               	vpand	%ymm7, %ymm3, %ymm3
               	vpshufb	%ymm1, %ymm4, %ymm1
               	vpshufb	%ymm3, %ymm5, %ymm3
               	vpxor	%ymm1, %ymm3, %ymm3
               	vmovdqa	%ymm3, <rip> # <addr>
               	vmovdqa	<rip>, %ymm1 # <addr>
               	vpsraw	$0x4, %ymm1, %ymm3
               	vpand	%ymm7, %ymm1, %ymm1
               	vpand	%ymm7, %ymm3, %ymm3
               	vpshufb	%ymm1, %ymm4, %ymm1
               	vpshufb	%ymm3, %ymm5, %ymm3
               	vpxor	%ymm1, %ymm3, %ymm3
               	vmovdqa	%ymm3, <rip> # <addr>
               	vmovdqa	<rip>, %ymm1 # <addr>
               	vpsraw	$0x4, %ymm1, %ymm3
               	vpand	%ymm7, %ymm1, %ymm1
               	vpand	%ymm7, %ymm3, %ymm3
               	vpshufb	%ymm1, %ymm4, %ymm1
               	vpshufb	%ymm3, %ymm5, %ymm3
               	vpxor	%ymm1, %ymm3, %ymm3
               	vmovdqa	%ymm3, <rip> # <addr>
               	vmovdqa	<rip>, %ymm1 # <addr>
               	vpsraw	$0x4, %ymm1, %ymm3
               	vpand	%ymm7, %ymm1, %ymm1
               	vpand	%ymm7, %ymm3, %ymm3
               	vpshufb	%ymm1, %ymm4, %ymm1
               	vpshufb	%ymm3, %ymm5, %ymm3
               	vpxor	%ymm1, %ymm3, %ymm3
               	vmovdqa	%ymm3, <rip> # <addr>
               	vmovdqa	<rip>, %ymm1 # <addr>
               	vpsraw	$0x4, %ymm1, %ymm3
               	vpand	%ymm7, %ymm1, %ymm1
               	vpand	%ymm7, %ymm3, %ymm3
               	vpshufb	%ymm1, %ymm4, %ymm1
               	vpshufb	%ymm3, %ymm5, %ymm3
               	vpxor	%ymm1, %ymm3, %ymm3
               	vmovdqa	%ymm3, <rip> # <addr>
               	vmovdqa	<rip>, %ymm1 # <addr>
               	vpsraw	$0x4, %ymm1, %ymm3
               	vpand	%ymm7, %ymm1, %ymm1
               	vpand	%ymm7, %ymm3, %ymm3
               	vpshufb	%ymm1, %ymm4, %ymm1
               	vpshufb	%ymm3, %ymm5, %ymm3
               	vpxor	%ymm1, %ymm3, %ymm3
               	vmovdqa	%ymm3, <rip> # <addr>
               	vmovdqa	<rip>, %ymm1 # <addr>
               	vpsraw	$0x4, %ymm1, %ymm3
               	vpand	%ymm7, %ymm1, %ymm1
               	vpand	%ymm7, %ymm3, %ymm3
               	vpshufb	%ymm1, %ymm4, %ymm1
               	vpshufb	%ymm3, %ymm5, %ymm3
               	vpxor	%ymm1, %ymm3, %ymm3
               	vmovdqa	%ymm3, <rip> # <addr>
               	vzeroupper
               	leaq	<rip>, %r11 # <addr>
               	leaq	<rip>, %rbx # <addr>
               	xorl	%r10d, %r10d
               	movzbq	(%rbx,%r10), %rbp
               	movzbq	(%r11,%r10), %rax
               	movl	$0xc3, %ecx
               	xorl	%esi, %esi
               	movq	%rsi, %rdx
               	movq	%rdx, %rdi
               	xorq	%rax, %rdi
               	testb	$0x1, %cl
               	cmovneq	%rdi, %rdx
               	movl	%eax, %edi
               	shll	%edi
               	movl	$0x1d, %r8d
               	testb	$-0x80, %al
               	cmoveq	%rsi, %r8
               	xorl	%r8d, %edi
               	movq	%rdi, %rax
               	andq	$0xff, %rax
               	shrq	%rcx
               	testq	%rcx, %rcx
               	jne	<addr>
               	cmpl	%edx, %ebp
               	jne	<addr>
               	incq	%r10
               	cmpl	$0x100, %r10d           # imm = 0x100
               	jb	<addr>
               	cmpl	$0x2, %r9d
               	jge	<addr>
               	xorl	%eax, %eax
               	popq	%rbx
               	popq	%rbp
               	retq
               	leaq	<rip>, %rdx # <addr>
               	leaq	<rip>, %rax # <addr>
               	leaq	0x400(%rax), %rsi
               	xorl	%eax, %eax
               	vpxor	%xmm0, %xmm0, %xmm0
               	leaq	(%rdx,%rax), %rcx
               	vmovups	%ymm0, (%rcx)
               	leaq	(%rsi,%rax), %rcx
               	vmovups	%ymm0, 0x100(%rcx)
               	vmovups	%ymm0, (%rcx)
               	addq	$0x20, %rax
               	cmpq	$0x100, %rax            # imm = 0x100
               	jne	<addr>
               	vzeroupper
               	vmovdqa64	<rip>, %zmm0 # <addr>
               	vpxorq	%zmm1, %zmm1, %zmm1
               	prefetchnta	<rip> # <addr>
               	vmovdqa64	<rip>, %zmm2 # <addr>
               	vmovdqa64	%zmm2, %zmm4
               	vmovdqa64	<rip>, %zmm6 # <addr>
               	prefetchnta	<rip> # <addr>
               	vpcmpgtb	%zmm4, %zmm1, %k1
               	vpmovm2b	%k1, %zmm5
               	vpaddb	%zmm4, %zmm4, %zmm4
               	vpandq	%zmm0, %zmm5, %zmm5
               	vpxorq	%zmm5, %zmm4, %zmm4
               	vpxorq	%zmm6, %zmm2, %zmm2
               	vpxorq	%zmm6, %zmm4, %zmm4
               	vmovdqa64	<rip>, %zmm6 # <addr>
               	prefetchnta	<rip> # <addr>
               	vpcmpgtb	%zmm4, %zmm1, %k1
               	vpmovm2b	%k1, %zmm5
               	vpaddb	%zmm4, %zmm4, %zmm4
               	vpandq	%zmm0, %zmm5, %zmm5
               	vpxorq	%zmm5, %zmm4, %zmm4
               	vpxorq	%zmm6, %zmm2, %zmm2
               	vpxorq	%zmm6, %zmm4, %zmm4
               	vmovdqa64	<rip>, %zmm6 # <addr>
               	vpcmpgtb	%zmm4, %zmm1, %k1
               	vpmovm2b	%k1, %zmm5
               	vpaddb	%zmm4, %zmm4, %zmm4
               	vpandq	%zmm0, %zmm5, %zmm5
               	vpxorq	%zmm5, %zmm4, %zmm4
               	vpxorq	%zmm6, %zmm2, %zmm2
               	vpxorq	%zmm6, %zmm4, %zmm4
               	vmovntdq	%zmm2, <rip> # <addr>
               	vmovntdq	%zmm4, <rip> # <addr>
               	prefetchnta	<rip> # <addr>
               	vmovdqa64	<rip>, %zmm2 # <addr>
               	vmovdqa64	%zmm2, %zmm4
               	vmovdqa64	<rip>, %zmm6 # <addr>
               	prefetchnta	<rip> # <addr>
               	vpcmpgtb	%zmm4, %zmm1, %k1
               	vpmovm2b	%k1, %zmm5
               	vpaddb	%zmm4, %zmm4, %zmm4
               	vpandq	%zmm0, %zmm5, %zmm5
               	vpxorq	%zmm5, %zmm4, %zmm4
               	vpxorq	%zmm6, %zmm2, %zmm2
               	vpxorq	%zmm6, %zmm4, %zmm4
               	vmovdqa64	<rip>, %zmm6 # <addr>
               	prefetchnta	<rip> # <addr>
               	vpcmpgtb	%zmm4, %zmm1, %k1
               	vpmovm2b	%k1, %zmm5
               	vpaddb	%zmm4, %zmm4, %zmm4
               	vpandq	%zmm0, %zmm5, %zmm5
               	vpxorq	%zmm5, %zmm4, %zmm4
               	vpxorq	%zmm6, %zmm2, %zmm2
               	vpxorq	%zmm6, %zmm4, %zmm4
               	vmovdqa64	<rip>, %zmm6 # <addr>
               	vpcmpgtb	%zmm4, %zmm1, %k1
               	vpmovm2b	%k1, %zmm5
               	vpaddb	%zmm4, %zmm4, %zmm4
               	vpandq	%zmm0, %zmm5, %zmm5
               	vpxorq	%zmm5, %zmm4, %zmm4
               	vpxorq	%zmm6, %zmm2, %zmm2
               	vpxorq	%zmm6, %zmm4, %zmm4
               	vmovntdq	%zmm2, <rip> # <addr>
               	vmovntdq	%zmm4, <rip> # <addr>
               	prefetchnta	<rip> # <addr>
               	vmovdqa64	<rip>, %zmm2 # <addr>
               	vmovdqa64	%zmm2, %zmm4
               	vmovdqa64	<rip>, %zmm6 # <addr>
               	prefetchnta	<rip> # <addr>
               	vpcmpgtb	%zmm4, %zmm1, %k1
               	vpmovm2b	%k1, %zmm5
               	vpaddb	%zmm4, %zmm4, %zmm4
               	vpandq	%zmm0, %zmm5, %zmm5
               	vpxorq	%zmm5, %zmm4, %zmm4
               	vpxorq	%zmm6, %zmm2, %zmm2
               	vpxorq	%zmm6, %zmm4, %zmm4
               	vmovdqa64	<rip>, %zmm6 # <addr>
               	prefetchnta	<rip> # <addr>
               	vpcmpgtb	%zmm4, %zmm1, %k1
               	vpmovm2b	%k1, %zmm5
               	vpaddb	%zmm4, %zmm4, %zmm4
               	vpandq	%zmm0, %zmm5, %zmm5
               	vpxorq	%zmm5, %zmm4, %zmm4
               	vpxorq	%zmm6, %zmm2, %zmm2
               	vpxorq	%zmm6, %zmm4, %zmm4
               	vmovdqa64	<rip>, %zmm6 # <addr>
               	vpcmpgtb	%zmm4, %zmm1, %k1
               	vpmovm2b	%k1, %zmm5
               	vpaddb	%zmm4, %zmm4, %zmm4
               	vpandq	%zmm0, %zmm5, %zmm5
               	vpxorq	%zmm5, %zmm4, %zmm4
               	vpxorq	%zmm6, %zmm2, %zmm2
               	vpxorq	%zmm6, %zmm4, %zmm4
               	vmovntdq	%zmm2, <rip> # <addr>
               	vmovntdq	%zmm4, <rip> # <addr>
               	prefetchnta	<rip> # <addr>
               	vmovdqa64	<rip>, %zmm2 # <addr>
               	vmovdqa64	%zmm2, %zmm4
               	vmovdqa64	<rip>, %zmm6 # <addr>
               	prefetchnta	<rip> # <addr>
               	vpcmpgtb	%zmm4, %zmm1, %k1
               	vpmovm2b	%k1, %zmm5
               	vpaddb	%zmm4, %zmm4, %zmm4
               	vpandq	%zmm0, %zmm5, %zmm5
               	vpxorq	%zmm5, %zmm4, %zmm4
               	vpxorq	%zmm6, %zmm2, %zmm2
               	vpxorq	%zmm6, %zmm4, %zmm4
               	vmovdqa64	<rip>, %zmm6 # <addr>
               	prefetchnta	<rip> # <addr>
               	vpcmpgtb	%zmm4, %zmm1, %k1
               	vpmovm2b	%k1, %zmm5
               	vpaddb	%zmm4, %zmm4, %zmm4
               	vpandq	%zmm0, %zmm5, %zmm5
               	vpxorq	%zmm5, %zmm4, %zmm4
               	vpxorq	%zmm6, %zmm2, %zmm2
               	vpxorq	%zmm6, %zmm4, %zmm4
               	vmovdqa64	<rip>, %zmm6 # <addr>
               	vpcmpgtb	%zmm4, %zmm1, %k1
               	vpmovm2b	%k1, %zmm5
               	vpaddb	%zmm4, %zmm4, %zmm4
               	vpandq	%zmm0, %zmm5, %zmm5
               	vpxorq	%zmm5, %zmm4, %zmm4
               	vpxorq	%zmm6, %zmm2, %zmm2
               	vpxorq	%zmm6, %zmm4, %zmm4
               	vmovntdq	%zmm2, <rip> # <addr>
               	vmovntdq	%zmm4, <rip> # <addr>
               	sfence
               	vzeroupper
               	leaq	<rip>, %rcx # <addr>
               	leaq	<rip>, %rdx # <addr>
               	xorl	%eax, %eax
               	movzbq	0x400(%rcx,%rax), %rsi
               	movzbq	(%rdx,%rax), %rdi
               	cmpl	%edi, %esi
               	jne	<addr>
               	incq	%rax
               	cmpl	$0x100, %eax            # imm = 0x100
               	jb	<addr>
               	leaq	<rip>, %rcx # <addr>
               	leaq	<rip>, %rdx # <addr>
               	xorl	%eax, %eax
               	movzbq	0x500(%rcx,%rax), %rsi
               	movzbq	(%rdx,%rax), %rdi
               	cmpl	%edi, %esi
               	jne	<addr>
               	incq	%rax
               	nopl	(%rax,%rax)
               	cmpl	$0x100, %eax            # imm = 0x100
               	jb	<addr>
               	vpbroadcastb	<rip>, %zmm7 # <addr>
               	vbroadcasti64x2	<rip>, %zmm4 # zmm4 = mem[0,1,0,1,0,1,0,1]
                                                # <addr>
               	vbroadcasti64x2	<rip>, %zmm5 # zmm5 = mem[0,1,0,1,0,1,0,1]
                                                # <addr>
               	vmovdqa64	<rip>, %zmm1 # <addr>
               	vpsraw	$0x4, %zmm1, %zmm3
               	vpandq	%zmm7, %zmm1, %zmm1
               	vpandq	%zmm7, %zmm3, %zmm3
               	vpshufb	%zmm1, %zmm4, %zmm1
               	vpshufb	%zmm3, %zmm5, %zmm3
               	vpxorq	%zmm1, %zmm3, %zmm3
               	vmovdqa64	%zmm3, <rip> # <addr>
               	vmovdqa64	<rip>, %zmm1 # <addr>
               	vpsraw	$0x4, %zmm1, %zmm3
               	vpandq	%zmm7, %zmm1, %zmm1
               	vpandq	%zmm7, %zmm3, %zmm3
               	vpshufb	%zmm1, %zmm4, %zmm1
               	vpshufb	%zmm3, %zmm5, %zmm3
               	vpxorq	%zmm1, %zmm3, %zmm3
               	vmovdqa64	%zmm3, <rip> # <addr>
               	vmovdqa64	<rip>, %zmm1 # <addr>
               	vpsraw	$0x4, %zmm1, %zmm3
               	vpandq	%zmm7, %zmm1, %zmm1
               	vpandq	%zmm7, %zmm3, %zmm3
               	vpshufb	%zmm1, %zmm4, %zmm1
               	vpshufb	%zmm3, %zmm5, %zmm3
               	vpxorq	%zmm1, %zmm3, %zmm3
               	vmovdqa64	%zmm3, <rip> # <addr>
               	vmovdqa64	<rip>, %zmm1 # <addr>
               	vpsraw	$0x4, %zmm1, %zmm3
               	vpandq	%zmm7, %zmm1, %zmm1
               	vpandq	%zmm7, %zmm3, %zmm3
               	vpshufb	%zmm1, %zmm4, %zmm1
               	vpshufb	%zmm3, %zmm5, %zmm3
               	vpxorq	%zmm1, %zmm3, %zmm3
               	vmovdqa64	%zmm3, <rip> # <addr>
               	vzeroupper
               	leaq	<rip>, %r10 # <addr>
               	leaq	<rip>, %r11 # <addr>
               	xorl	%r8d, %r8d
               	movzbq	(%r11,%r8), %rbx
               	movzbq	(%r10,%r8), %rax
               	movl	$0xc3, %ecx
               	xorl	%esi, %esi
               	movq	%rsi, %rdx
               	movq	%rdx, %rdi
               	xorq	%rax, %rdi
               	testb	$0x1, %cl
               	cmovneq	%rdi, %rdx
               	movl	%eax, %edi
               	shll	%edi
               	movl	$0x1d, %r9d
               	testb	$-0x80, %al
               	cmoveq	%rsi, %r9
               	xorl	%r9d, %edi
               	movq	%rdi, %rax
               	andq	$0xff, %rax
               	shrq	%rcx
               	testq	%rcx, %rcx
               	jne	<addr>
               	cmpl	%edx, %ebx
               	jne	<addr>
               	incq	%r8
               	cmpl	$0x100, %r8d            # imm = 0x100
               	jb	<addr>
               	xorl	%eax, %eax
               	popq	%rbx
               	popq	%rbp
               	retq
               	movl	$0x6, %eax
               	popq	%rbx
               	popq	%rbp
               	retq
               	movl	$0x5, %eax
               	popq	%rbx
               	popq	%rbp
               	retq
               	movl	$0x4, %eax
               	popq	%rbx
               	popq	%rbp
               	retq
               	movl	$0x3, %eax
               	popq	%rbx
               	popq	%rbp
               	retq
               	movl	$0x2, %eax
               	popq	%rbx
               	popq	%rbp
               	retq
               	movl	$0x1, %eax
               	popq	%rbx
               	popq	%rbp
               	retq
               	movl	$0x1, %eax
               	xorl	%ecx, %ecx
               	cpuid
               	testl	$0x8000000, %ecx        # imm = 0x8000000
               	jne	<addr>
               	xorl	%r9d, %r9d
               	jmp	<addr>
               	xorl	%ecx, %ecx
               	xgetbv
               	movq	%rax, %rsi
               	movl	%esi, %eax
               	andl	$0x6, %eax
               	cmpl	$0x6, %eax
               	je	<addr>
               	xorl	%r9d, %r9d
               	jmp	<addr>
               	movl	$0x7, %eax
               	xorl	%ecx, %ecx
               	cpuid
               	testb	$0x20, %bl
               	jne	<addr>
               	xorl	%r9d, %r9d
               	jmp	<addr>
               	testl	$0x10000, %ebx          # imm = 0x10000
               	je	<addr>
               	testl	$0x40000000, %ebx       # imm = 0x40000000
               	je	<addr>
               	andl	$0xe0, %esi
               	cmpl	$0xe0, %esi
               	jne	<addr>
               	movl	$0x2, %r9d
               	jmp	<addr>
               	movl	$0x1, %r9d
               	jmp	<addr>
