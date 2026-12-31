
atomic_orders.x64:	file format elf64-x86-64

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

<llong_ops>:
               	leaq	<rip>, %rax # <addr>
               	movabsq	$-0x12a05f200, %rdx     # imm = 0xFFFFFFFED5FA0E00
               	movq	%rdx, <rip> # <addr>
               	movl	$0x3, %ecx
               	movq	%rcx, %rsi
               	lock
               	xaddq	%rsi, (%rax)
               	movabsq	$-0x12a05f200, %r11     # imm = 0xFFFFFFFED5FA0E00
               	movq	%rsi, %rax
               	cmpq	%r11, %rsi
               	jne	<addr>
               	movq	<rip>, %rax # <addr>
               	movabsq	$-0x12a05f1fd, %r11     # imm = 0xFFFFFFFED5FA0E03
               	cmpq	%r11, %rax
               	je	<addr>
               	movl	$0x8f, %eax
               	retq
               	leaq	<rip>, %rax # <addr>
               	movq	%rdx, <rip> # <addr>
               	movq	%rcx, %rsi
               	negq	%rsi
               	lock
               	xaddq	%rsi, (%rax)
               	movabsq	$-0x12a05f200, %r11     # imm = 0xFFFFFFFED5FA0E00
               	movq	%rsi, %rax
               	cmpq	%r11, %rsi
               	jne	<addr>
               	movq	<rip>, %rax # <addr>
               	movabsq	$-0x12a05f203, %r11     # imm = 0xFFFFFFFED5FA0DFD
               	cmpq	%r11, %rax
               	je	<addr>
               	movl	$0x8f, %eax
               	retq
               	leaq	<rip>, %rsi # <addr>
               	movq	%rdx, <rip> # <addr>
               	movl	$0x6, %edi
               	movq	(%rsi), %rax
               	movq	%rax, %r10
               	andq	%rdi, %r10
               	lock
               	cmpxchgq	%r10, (%rsi)
               	jne	<addr>
               	movabsq	$-0x12a05f200, %r11     # imm = 0xFFFFFFFED5FA0E00
               	cmpq	%r11, %rax
               	jne	<addr>
               	cmpq	$0x0, <rip> # <addr>
               	je	<addr>
               	movl	$0x8f, %eax
               	retq
               	leaq	<rip>, %rsi # <addr>
               	movq	%rdx, <rip> # <addr>
               	movq	(%rsi), %rax
               	movq	%rax, %r10
               	orq	%rdi, %r10
               	lock
               	cmpxchgq	%r10, (%rsi)
               	jne	<addr>
               	movabsq	$-0x12a05f200, %r11     # imm = 0xFFFFFFFED5FA0E00
               	cmpq	%r11, %rax
               	jne	<addr>
               	movq	<rip>, %rax # <addr>
               	movabsq	$-0x12a05f1fa, %r11     # imm = 0xFFFFFFFED5FA0E06
               	cmpq	%r11, %rax
               	je	<addr>
               	movl	$0x8f, %eax
               	retq
               	leaq	<rip>, %rsi # <addr>
               	movq	%rdx, <rip> # <addr>
               	movq	(%rsi), %rax
               	movq	%rax, %r10
               	xorq	%rdi, %r10
               	lock
               	cmpxchgq	%r10, (%rsi)
               	jne	<addr>
               	movabsq	$-0x12a05f200, %r11     # imm = 0xFFFFFFFED5FA0E00
               	cmpq	%r11, %rax
               	jne	<addr>
               	movq	<rip>, %rax # <addr>
               	movabsq	$-0x12a05f1fa, %r11     # imm = 0xFFFFFFFED5FA0E06
               	cmpq	%r11, %rax
               	je	<addr>
               	movl	$0x8f, %eax
               	retq
               	leaq	<rip>, %rax # <addr>
               	movq	%rdx, <rip> # <addr>
               	movl	$0x9, %esi
               	movq	%rsi, %r8
               	xchgq	%r8, (%rax)
               	movabsq	$-0x12a05f200, %r11     # imm = 0xFFFFFFFED5FA0E00
               	movq	%r8, %rax
               	cmpq	%r11, %r8
               	jne	<addr>
               	cmpq	$0x9, <rip> # <addr>
               	je	<addr>
               	movl	$0x8f, %eax
               	retq
               	leaq	<rip>, %rax # <addr>
               	movq	%rdx, <rip> # <addr>
               	movq	%rcx, %r8
               	lock
               	xaddq	%r8, (%rax)
               	leaq	0x3(%r8), %rax
               	movabsq	$-0x12a05f1fd, %r11     # imm = 0xFFFFFFFED5FA0E03
               	cmpq	%r11, %rax
               	jne	<addr>
               	movq	<rip>, %rax # <addr>
               	movabsq	$-0x12a05f1fd, %r11     # imm = 0xFFFFFFFED5FA0E03
               	cmpq	%r11, %rax
               	je	<addr>
               	movl	$0x8f, %eax
               	retq
               	leaq	<rip>, %rax # <addr>
               	movq	%rdx, <rip> # <addr>
               	movq	%rcx, %r8
               	negq	%r8
               	lock
               	xaddq	%r8, (%rax)
               	leaq	-0x3(%r8), %rax
               	movabsq	$-0x12a05f203, %r11     # imm = 0xFFFFFFFED5FA0DFD
               	cmpq	%r11, %rax
               	jne	<addr>
               	movq	<rip>, %rax # <addr>
               	movabsq	$-0x12a05f203, %r11     # imm = 0xFFFFFFFED5FA0DFD
               	cmpq	%r11, %rax
               	je	<addr>
               	movl	$0x8f, %eax
               	retq
               	leaq	<rip>, %r8 # <addr>
               	movq	%rdx, <rip> # <addr>
               	movq	(%r8), %rax
               	movq	%rax, %r10
               	andq	%rdi, %r10
               	lock
               	cmpxchgq	%r10, (%r8)
               	jne	<addr>
               	andl	%edi, %eax
               	testl	%eax, %eax
               	jne	<addr>
               	cmpq	$0x0, <rip> # <addr>
               	je	<addr>
               	movl	$0x8f, %eax
               	retq
               	leaq	<rip>, %r8 # <addr>
               	movq	%rdx, <rip> # <addr>
               	movq	(%r8), %rax
               	movq	%rax, %r10
               	orq	%rdi, %r10
               	lock
               	cmpxchgq	%r10, (%r8)
               	jne	<addr>
               	orq	%rdi, %rax
               	movabsq	$-0x12a05f1fa, %r11     # imm = 0xFFFFFFFED5FA0E06
               	cmpq	%r11, %rax
               	jne	<addr>
               	movq	<rip>, %rax # <addr>
               	movabsq	$-0x12a05f1fa, %r11     # imm = 0xFFFFFFFED5FA0E06
               	cmpq	%r11, %rax
               	je	<addr>
               	movl	$0x8f, %eax
               	retq
               	leaq	<rip>, %r8 # <addr>
               	movq	%rdx, <rip> # <addr>
               	movq	(%r8), %rax
               	movq	%rax, %r10
               	xorq	%rdi, %r10
               	lock
               	cmpxchgq	%r10, (%r8)
               	jne	<addr>
               	xorq	%rdi, %rax
               	movabsq	$-0x12a05f1fa, %r11     # imm = 0xFFFFFFFED5FA0E06
               	cmpq	%r11, %rax
               	jne	<addr>
               	movq	<rip>, %rax # <addr>
               	movabsq	$-0x12a05f1fa, %r11     # imm = 0xFFFFFFFED5FA0E06
               	cmpq	%r11, %rax
               	je	<addr>
               	movl	$0x8f, %eax
               	retq
               	leaq	<rip>, %rdi # <addr>
               	movq	%rdx, <rip> # <addr>
               	lock
               	addq	%rcx, (%rdi)
               	lock
               	subq	$0x1, (%rdi)
               	movq	<rip>, %rax # <addr>
               	movabsq	$-0x12a05f1fe, %r11     # imm = 0xFFFFFFFED5FA0E02
               	cmpq	%r11, %rax
               	je	<addr>
               	movl	$0x8f, %eax
               	retq
               	movq	%rdx, <rip> # <addr>
               	lock
               	andq	$0xe, (%rdi)
               	lock
               	orq	$0x1, (%rdi)
               	lock
               	xorq	%rcx, (%rdi)
               	cmpq	$0x2, <rip> # <addr>
               	je	<addr>
               	movl	$0x8f, %eax
               	retq
               	movq	%rdx, <rip> # <addr>
               	movl	$0x5, %r8d
               	movq	%r8, %r10
               	xchgq	%r10, (%rdi)
               	cmpq	$0x5, <rip> # <addr>
               	je	<addr>
               	movl	$0x8f, %eax
               	retq
               	movq	%rdx, <rip> # <addr>
               	movq	%rcx, %rax
               	lock
               	xaddq	%rax, (%rdi)
               	movabsq	$-0x12a05f200, %r11     # imm = 0xFFFFFFFED5FA0E00
               	cmpq	%r11, %rax
               	jne	<addr>
               	movq	<rip>, %rax # <addr>
               	movabsq	$-0x12a05f1fd, %r11     # imm = 0xFFFFFFFED5FA0E03
               	cmpq	%r11, %rax
               	je	<addr>
               	movl	$0x8f, %eax
               	retq
               	leaq	<rip>, %rax # <addr>
               	movq	%rdx, <rip> # <addr>
               	movq	%rcx, %rdi
               	negq	%rdi
               	lock
               	xaddq	%rdi, (%rax)
               	movabsq	$-0x12a05f200, %r11     # imm = 0xFFFFFFFED5FA0E00
               	movq	%rdi, %rax
               	cmpq	%r11, %rdi
               	jne	<addr>
               	movq	<rip>, %rax # <addr>
               	movabsq	$-0x12a05f203, %r11     # imm = 0xFFFFFFFED5FA0DFD
               	cmpq	%r11, %rax
               	je	<addr>
               	movl	$0x8f, %eax
               	retq
               	leaq	<rip>, %r9 # <addr>
               	movq	%rdx, <rip> # <addr>
               	movl	$0x6, %edi
               	movq	(%r9), %rax
               	movq	%rax, %r10
               	andq	%rdi, %r10
               	lock
               	cmpxchgq	%r10, (%r9)
               	jne	<addr>
               	movabsq	$-0x12a05f200, %r11     # imm = 0xFFFFFFFED5FA0E00
               	cmpq	%r11, %rax
               	jne	<addr>
               	cmpq	$0x0, <rip> # <addr>
               	je	<addr>
               	movl	$0x8f, %eax
               	retq
               	leaq	<rip>, %r9 # <addr>
               	movq	%rdx, <rip> # <addr>
               	movq	(%r9), %rax
               	movq	%rax, %r10
               	orq	%rdi, %r10
               	lock
               	cmpxchgq	%r10, (%r9)
               	jne	<addr>
               	movabsq	$-0x12a05f200, %r11     # imm = 0xFFFFFFFED5FA0E00
               	cmpq	%r11, %rax
               	jne	<addr>
               	movq	<rip>, %rax # <addr>
               	movabsq	$-0x12a05f1fa, %r11     # imm = 0xFFFFFFFED5FA0E06
               	cmpq	%r11, %rax
               	je	<addr>
               	movl	$0x8f, %eax
               	retq
               	leaq	<rip>, %r9 # <addr>
               	movabsq	$-0x12a05f200, %rdx     # imm = 0xFFFFFFFED5FA0E00
               	movq	%rdx, <rip> # <addr>
               	movq	(%r9), %rax
               	movq	%rax, %r10
               	xorq	%rdi, %r10
               	lock
               	cmpxchgq	%r10, (%r9)
               	jne	<addr>
               	movabsq	$-0x12a05f200, %r11     # imm = 0xFFFFFFFED5FA0E00
               	cmpq	%r11, %rax
               	jne	<addr>
               	movq	<rip>, %rax # <addr>
               	movabsq	$-0x12a05f1fa, %r11     # imm = 0xFFFFFFFED5FA0E06
               	cmpq	%r11, %rax
               	je	<addr>
               	movl	$0x8f, %eax
               	retq
               	leaq	<rip>, %rax # <addr>
               	movq	%rdx, <rip> # <addr>
               	movq	%rsi, %rdi
               	xchgq	%rdi, (%rax)
               	movabsq	$-0x12a05f200, %r11     # imm = 0xFFFFFFFED5FA0E00
               	movq	%rdi, %rax
               	cmpq	%r11, %rdi
               	jne	<addr>
               	cmpq	$0x9, <rip> # <addr>
               	je	<addr>
               	movl	$0x8f, %eax
               	retq
               	leaq	<rip>, %rax # <addr>
               	movq	%rdx, <rip> # <addr>
               	movq	%rcx, %rdi
               	lock
               	xaddq	%rdi, (%rax)
               	leaq	0x3(%rdi), %rax
               	movabsq	$-0x12a05f1fd, %r11     # imm = 0xFFFFFFFED5FA0E03
               	cmpq	%r11, %rax
               	jne	<addr>
               	movq	<rip>, %rax # <addr>
               	movabsq	$-0x12a05f1fd, %r11     # imm = 0xFFFFFFFED5FA0E03
               	cmpq	%r11, %rax
               	je	<addr>
               	movl	$0x8f, %eax
               	retq
               	leaq	<rip>, %rax # <addr>
               	movq	%rdx, <rip> # <addr>
               	movq	%rcx, %rdi
               	negq	%rdi
               	lock
               	xaddq	%rdi, (%rax)
               	leaq	-0x3(%rdi), %rax
               	movabsq	$-0x12a05f203, %r11     # imm = 0xFFFFFFFED5FA0DFD
               	cmpq	%r11, %rax
               	jne	<addr>
               	movq	<rip>, %rax # <addr>
               	movabsq	$-0x12a05f203, %r11     # imm = 0xFFFFFFFED5FA0DFD
               	cmpq	%r11, %rax
               	je	<addr>
               	movl	$0x8f, %eax
               	retq
               	leaq	<rip>, %r9 # <addr>
               	movq	%rdx, <rip> # <addr>
               	movl	$0x6, %edi
               	movq	(%r9), %rax
               	movq	%rax, %r10
               	andq	%rdi, %r10
               	lock
               	cmpxchgq	%r10, (%r9)
               	jne	<addr>
               	andl	%edi, %eax
               	testl	%eax, %eax
               	jne	<addr>
               	cmpq	$0x0, <rip> # <addr>
               	je	<addr>
               	movl	$0x8f, %eax
               	retq
               	leaq	<rip>, %r9 # <addr>
               	movq	%rdx, <rip> # <addr>
               	movq	(%r9), %rax
               	movq	%rax, %r10
               	orq	%rdi, %r10
               	lock
               	cmpxchgq	%r10, (%r9)
               	jne	<addr>
               	orq	%rdi, %rax
               	movabsq	$-0x12a05f1fa, %r11     # imm = 0xFFFFFFFED5FA0E06
               	cmpq	%r11, %rax
               	jne	<addr>
               	movq	<rip>, %rax # <addr>
               	movabsq	$-0x12a05f1fa, %r11     # imm = 0xFFFFFFFED5FA0E06
               	cmpq	%r11, %rax
               	je	<addr>
               	movl	$0x8f, %eax
               	retq
               	leaq	<rip>, %r9 # <addr>
               	movabsq	$-0x12a05f200, %rdx     # imm = 0xFFFFFFFED5FA0E00
               	movq	%rdx, <rip> # <addr>
               	movq	(%r9), %rax
               	movq	%rax, %r10
               	xorq	%rdi, %r10
               	lock
               	cmpxchgq	%r10, (%r9)
               	jne	<addr>
               	xorq	%rdi, %rax
               	movabsq	$-0x12a05f1fa, %r11     # imm = 0xFFFFFFFED5FA0E06
               	cmpq	%r11, %rax
               	jne	<addr>
               	movq	<rip>, %rax # <addr>
               	movabsq	$-0x12a05f1fa, %r11     # imm = 0xFFFFFFFED5FA0E06
               	cmpq	%r11, %rax
               	je	<addr>
               	movl	$0x8f, %eax
               	retq
               	leaq	<rip>, %rdi # <addr>
               	movq	%rdx, <rip> # <addr>
               	lock
               	addq	%rcx, (%rdi)
               	lock
               	subq	$0x1, (%rdi)
               	movq	<rip>, %rax # <addr>
               	movabsq	$-0x12a05f1fe, %r11     # imm = 0xFFFFFFFED5FA0E02
               	cmpq	%r11, %rax
               	je	<addr>
               	movl	$0x8f, %eax
               	retq
               	movq	%rdx, <rip> # <addr>
               	lock
               	andq	$0xe, (%rdi)
               	lock
               	orq	$0x1, (%rdi)
               	lock
               	xorq	%rcx, (%rdi)
               	cmpq	$0x2, <rip> # <addr>
               	je	<addr>
               	movl	$0x8f, %eax
               	retq
               	movq	%rdx, <rip> # <addr>
               	movq	%r8, %r10
               	xchgq	%r10, (%rdi)
               	cmpq	$0x5, <rip> # <addr>
               	je	<addr>
               	movl	$0x8f, %eax
               	retq
               	movq	%rdx, <rip> # <addr>
               	movq	%rcx, %rax
               	lock
               	xaddq	%rax, (%rdi)
               	movabsq	$-0x12a05f200, %r11     # imm = 0xFFFFFFFED5FA0E00
               	cmpq	%r11, %rax
               	jne	<addr>
               	movq	<rip>, %rax # <addr>
               	movabsq	$-0x12a05f1fd, %r11     # imm = 0xFFFFFFFED5FA0E03
               	cmpq	%r11, %rax
               	je	<addr>
               	movl	$0x8f, %eax
               	retq
               	leaq	<rip>, %rax # <addr>
               	movq	%rdx, <rip> # <addr>
               	movq	%rcx, %rdi
               	negq	%rdi
               	lock
               	xaddq	%rdi, (%rax)
               	movabsq	$-0x12a05f200, %r11     # imm = 0xFFFFFFFED5FA0E00
               	movq	%rdi, %rax
               	cmpq	%r11, %rdi
               	jne	<addr>
               	movq	<rip>, %rax # <addr>
               	movabsq	$-0x12a05f203, %r11     # imm = 0xFFFFFFFED5FA0DFD
               	cmpq	%r11, %rax
               	je	<addr>
               	movl	$0x8f, %eax
               	retq
               	leaq	<rip>, %r9 # <addr>
               	movq	%rdx, <rip> # <addr>
               	movl	$0x6, %edi
               	movq	(%r9), %rax
               	movq	%rax, %r10
               	andq	%rdi, %r10
               	lock
               	cmpxchgq	%r10, (%r9)
               	jne	<addr>
               	movabsq	$-0x12a05f200, %r11     # imm = 0xFFFFFFFED5FA0E00
               	cmpq	%r11, %rax
               	jne	<addr>
               	cmpq	$0x0, <rip> # <addr>
               	je	<addr>
               	movl	$0x8f, %eax
               	retq
               	leaq	<rip>, %r9 # <addr>
               	movq	%rdx, <rip> # <addr>
               	movq	(%r9), %rax
               	movq	%rax, %r10
               	orq	%rdi, %r10
               	lock
               	cmpxchgq	%r10, (%r9)
               	jne	<addr>
               	movabsq	$-0x12a05f200, %r11     # imm = 0xFFFFFFFED5FA0E00
               	cmpq	%r11, %rax
               	jne	<addr>
               	movq	<rip>, %rax # <addr>
               	movabsq	$-0x12a05f1fa, %r11     # imm = 0xFFFFFFFED5FA0E06
               	cmpq	%r11, %rax
               	je	<addr>
               	movl	$0x8f, %eax
               	retq
               	leaq	<rip>, %r9 # <addr>
               	movabsq	$-0x12a05f200, %rdx     # imm = 0xFFFFFFFED5FA0E00
               	movq	%rdx, <rip> # <addr>
               	movq	(%r9), %rax
               	movq	%rax, %r10
               	xorq	%rdi, %r10
               	lock
               	cmpxchgq	%r10, (%r9)
               	jne	<addr>
               	movabsq	$-0x12a05f200, %r11     # imm = 0xFFFFFFFED5FA0E00
               	cmpq	%r11, %rax
               	jne	<addr>
               	movq	<rip>, %rax # <addr>
               	movabsq	$-0x12a05f1fa, %r11     # imm = 0xFFFFFFFED5FA0E06
               	cmpq	%r11, %rax
               	je	<addr>
               	movl	$0x8f, %eax
               	retq
               	leaq	<rip>, %rax # <addr>
               	movq	%rdx, <rip> # <addr>
               	movq	%rsi, %rdi
               	xchgq	%rdi, (%rax)
               	movabsq	$-0x12a05f200, %r11     # imm = 0xFFFFFFFED5FA0E00
               	movq	%rdi, %rax
               	cmpq	%r11, %rdi
               	jne	<addr>
               	cmpq	$0x9, <rip> # <addr>
               	je	<addr>
               	movl	$0x8f, %eax
               	retq
               	leaq	<rip>, %rax # <addr>
               	movq	%rdx, <rip> # <addr>
               	movq	%rcx, %rdi
               	lock
               	xaddq	%rdi, (%rax)
               	leaq	0x3(%rdi), %rax
               	movabsq	$-0x12a05f1fd, %r11     # imm = 0xFFFFFFFED5FA0E03
               	cmpq	%r11, %rax
               	jne	<addr>
               	movq	<rip>, %rax # <addr>
               	movabsq	$-0x12a05f1fd, %r11     # imm = 0xFFFFFFFED5FA0E03
               	cmpq	%r11, %rax
               	je	<addr>
               	movl	$0x8f, %eax
               	retq
               	leaq	<rip>, %rax # <addr>
               	movq	%rdx, <rip> # <addr>
               	movq	%rcx, %rdi
               	negq	%rdi
               	lock
               	xaddq	%rdi, (%rax)
               	leaq	-0x3(%rdi), %rax
               	movabsq	$-0x12a05f203, %r11     # imm = 0xFFFFFFFED5FA0DFD
               	cmpq	%r11, %rax
               	jne	<addr>
               	movq	<rip>, %rax # <addr>
               	movabsq	$-0x12a05f203, %r11     # imm = 0xFFFFFFFED5FA0DFD
               	cmpq	%r11, %rax
               	je	<addr>
               	movl	$0x8f, %eax
               	retq
               	leaq	<rip>, %r9 # <addr>
               	movq	%rdx, <rip> # <addr>
               	movl	$0x6, %edi
               	movq	(%r9), %rax
               	movq	%rax, %r10
               	andq	%rdi, %r10
               	lock
               	cmpxchgq	%r10, (%r9)
               	jne	<addr>
               	andl	%edi, %eax
               	testl	%eax, %eax
               	jne	<addr>
               	cmpq	$0x0, <rip> # <addr>
               	je	<addr>
               	movl	$0x8f, %eax
               	retq
               	leaq	<rip>, %r9 # <addr>
               	movq	%rdx, <rip> # <addr>
               	movq	(%r9), %rax
               	movq	%rax, %r10
               	orq	%rdi, %r10
               	lock
               	cmpxchgq	%r10, (%r9)
               	jne	<addr>
               	orq	%rdi, %rax
               	movabsq	$-0x12a05f1fa, %r11     # imm = 0xFFFFFFFED5FA0E06
               	cmpq	%r11, %rax
               	jne	<addr>
               	movq	<rip>, %rax # <addr>
               	movabsq	$-0x12a05f1fa, %r11     # imm = 0xFFFFFFFED5FA0E06
               	cmpq	%r11, %rax
               	je	<addr>
               	movl	$0x8f, %eax
               	retq
               	leaq	<rip>, %rdx # <addr>
               	movabsq	$-0x12a05f200, %r9      # imm = 0xFFFFFFFED5FA0E00
               	movq	%r9, <rip> # <addr>
               	movq	(%rdx), %rax
               	movq	%rax, %r10
               	xorq	%rdi, %r10
               	lock
               	cmpxchgq	%r10, (%rdx)
               	jne	<addr>
               	xorq	%rdi, %rax
               	movabsq	$-0x12a05f1fa, %r11     # imm = 0xFFFFFFFED5FA0E06
               	cmpq	%r11, %rax
               	jne	<addr>
               	movq	<rip>, %rax # <addr>
               	movabsq	$-0x12a05f1fa, %r11     # imm = 0xFFFFFFFED5FA0E06
               	cmpq	%r11, %rax
               	je	<addr>
               	movl	$0x8f, %eax
               	retq
               	leaq	<rip>, %rdx # <addr>
               	movq	%r9, <rip> # <addr>
               	lock
               	addq	%rcx, (%rdx)
               	lock
               	subq	$0x1, (%rdx)
               	movq	<rip>, %rax # <addr>
               	movabsq	$-0x12a05f1fe, %r11     # imm = 0xFFFFFFFED5FA0E02
               	cmpq	%r11, %rax
               	je	<addr>
               	movl	$0x8f, %eax
               	retq
               	movq	%r9, <rip> # <addr>
               	lock
               	andq	$0xe, (%rdx)
               	lock
               	orq	$0x1, (%rdx)
               	lock
               	xorq	%rcx, (%rdx)
               	cmpq	$0x2, <rip> # <addr>
               	je	<addr>
               	movl	$0x8f, %eax
               	retq
               	movabsq	$-0x12a05f200, %rdi     # imm = 0xFFFFFFFED5FA0E00
               	movq	%rdi, <rip> # <addr>
               	movq	%r8, %r10
               	xchgq	%r10, (%rdx)
               	cmpq	$0x5, <rip> # <addr>
               	je	<addr>
               	movl	$0x8f, %eax
               	retq
               	movq	%rdi, <rip> # <addr>
               	movq	%rcx, %rax
               	lock
               	xaddq	%rax, (%rdx)
               	movabsq	$-0x12a05f200, %r11     # imm = 0xFFFFFFFED5FA0E00
               	cmpq	%r11, %rax
               	jne	<addr>
               	movq	<rip>, %rax # <addr>
               	movabsq	$-0x12a05f1fd, %r11     # imm = 0xFFFFFFFED5FA0E03
               	cmpq	%r11, %rax
               	je	<addr>
               	movl	$0x8f, %eax
               	retq
               	leaq	<rip>, %rax # <addr>
               	movq	%rdi, <rip> # <addr>
               	movq	%rcx, %rdx
               	negq	%rdx
               	lock
               	xaddq	%rdx, (%rax)
               	movabsq	$-0x12a05f200, %r11     # imm = 0xFFFFFFFED5FA0E00
               	movq	%rdx, %rax
               	cmpq	%r11, %rdx
               	jne	<addr>
               	movq	<rip>, %rax # <addr>
               	movabsq	$-0x12a05f203, %r11     # imm = 0xFFFFFFFED5FA0DFD
               	cmpq	%r11, %rax
               	je	<addr>
               	movl	$0x8f, %eax
               	retq
               	leaq	<rip>, %rdx # <addr>
               	movq	%rdi, <rip> # <addr>
               	movl	$0x6, %r8d
               	movq	(%rdx), %rax
               	movq	%rax, %r10
               	andq	%r8, %r10
               	lock
               	cmpxchgq	%r10, (%rdx)
               	jne	<addr>
               	movabsq	$-0x12a05f200, %r11     # imm = 0xFFFFFFFED5FA0E00
               	cmpq	%r11, %rax
               	jne	<addr>
               	cmpq	$0x0, <rip> # <addr>
               	je	<addr>
               	movl	$0x8f, %eax
               	retq
               	leaq	<rip>, %rdx # <addr>
               	movq	%rdi, <rip> # <addr>
               	movq	(%rdx), %rax
               	movq	%rax, %r10
               	orq	%r8, %r10
               	lock
               	cmpxchgq	%r10, (%rdx)
               	jne	<addr>
               	movabsq	$-0x12a05f200, %r11     # imm = 0xFFFFFFFED5FA0E00
               	cmpq	%r11, %rax
               	jne	<addr>
               	movq	<rip>, %rax # <addr>
               	movabsq	$-0x12a05f1fa, %r11     # imm = 0xFFFFFFFED5FA0E06
               	cmpq	%r11, %rax
               	je	<addr>
               	movl	$0x8f, %eax
               	retq
               	leaq	<rip>, %rdi # <addr>
               	movabsq	$-0x12a05f200, %rdx     # imm = 0xFFFFFFFED5FA0E00
               	movq	%rdx, <rip> # <addr>
               	movq	(%rdi), %rax
               	movq	%rax, %r10
               	xorq	%r8, %r10
               	lock
               	cmpxchgq	%r10, (%rdi)
               	jne	<addr>
               	movabsq	$-0x12a05f200, %r11     # imm = 0xFFFFFFFED5FA0E00
               	cmpq	%r11, %rax
               	jne	<addr>
               	movq	<rip>, %rax # <addr>
               	movabsq	$-0x12a05f1fa, %r11     # imm = 0xFFFFFFFED5FA0E06
               	cmpq	%r11, %rax
               	je	<addr>
               	movl	$0x8f, %eax
               	retq
               	leaq	<rip>, %rax # <addr>
               	movq	%rdx, <rip> # <addr>
               	movq	%rsi, %rdi
               	xchgq	%rdi, (%rax)
               	movabsq	$-0x12a05f200, %r11     # imm = 0xFFFFFFFED5FA0E00
               	movq	%rdi, %rax
               	cmpq	%r11, %rdi
               	jne	<addr>
               	cmpq	$0x9, <rip> # <addr>
               	je	<addr>
               	movl	$0x8f, %eax
               	retq
               	leaq	<rip>, %rax # <addr>
               	movq	%rdx, <rip> # <addr>
               	movq	%rcx, %rdi
               	lock
               	xaddq	%rdi, (%rax)
               	leaq	0x3(%rdi), %rax
               	movabsq	$-0x12a05f1fd, %r11     # imm = 0xFFFFFFFED5FA0E03
               	cmpq	%r11, %rax
               	jne	<addr>
               	movq	<rip>, %rax # <addr>
               	movabsq	$-0x12a05f1fd, %r11     # imm = 0xFFFFFFFED5FA0E03
               	cmpq	%r11, %rax
               	je	<addr>
               	movl	$0x8f, %eax
               	retq
               	leaq	<rip>, %rax # <addr>
               	movq	%rdx, <rip> # <addr>
               	movq	%rcx, %rdi
               	negq	%rdi
               	lock
               	xaddq	%rdi, (%rax)
               	leaq	-0x3(%rdi), %rax
               	movabsq	$-0x12a05f203, %r11     # imm = 0xFFFFFFFED5FA0DFD
               	cmpq	%r11, %rax
               	jne	<addr>
               	movq	<rip>, %rax # <addr>
               	movabsq	$-0x12a05f203, %r11     # imm = 0xFFFFFFFED5FA0DFD
               	cmpq	%r11, %rax
               	je	<addr>
               	movl	$0x8f, %eax
               	retq
               	leaq	<rip>, %r8 # <addr>
               	movq	%rdx, <rip> # <addr>
               	movl	$0x6, %edi
               	movq	(%r8), %rax
               	movq	%rax, %r10
               	andq	%rdi, %r10
               	lock
               	cmpxchgq	%r10, (%r8)
               	jne	<addr>
               	andl	%edi, %eax
               	testl	%eax, %eax
               	jne	<addr>
               	cmpq	$0x0, <rip> # <addr>
               	je	<addr>
               	movl	$0x8f, %eax
               	retq
               	leaq	<rip>, %r8 # <addr>
               	movq	%rdx, <rip> # <addr>
               	movq	(%r8), %rax
               	movq	%rax, %r10
               	orq	%rdi, %r10
               	lock
               	cmpxchgq	%r10, (%r8)
               	jne	<addr>
               	orq	%rdi, %rax
               	movabsq	$-0x12a05f1fa, %r11     # imm = 0xFFFFFFFED5FA0E06
               	cmpq	%r11, %rax
               	jne	<addr>
               	movq	<rip>, %rax # <addr>
               	movabsq	$-0x12a05f1fa, %r11     # imm = 0xFFFFFFFED5FA0E06
               	cmpq	%r11, %rax
               	je	<addr>
               	movl	$0x8f, %eax
               	retq
               	leaq	<rip>, %rdx # <addr>
               	movabsq	$-0x12a05f200, %r8      # imm = 0xFFFFFFFED5FA0E00
               	movq	%r8, <rip> # <addr>
               	movq	(%rdx), %rax
               	movq	%rax, %r10
               	xorq	%rdi, %r10
               	lock
               	cmpxchgq	%r10, (%rdx)
               	jne	<addr>
               	xorq	%rdi, %rax
               	movabsq	$-0x12a05f1fa, %r11     # imm = 0xFFFFFFFED5FA0E06
               	cmpq	%r11, %rax
               	jne	<addr>
               	movq	<rip>, %rax # <addr>
               	movabsq	$-0x12a05f1fa, %r11     # imm = 0xFFFFFFFED5FA0E06
               	cmpq	%r11, %rax
               	je	<addr>
               	movl	$0x8f, %eax
               	retq
               	leaq	<rip>, %rdx # <addr>
               	movq	%r8, <rip> # <addr>
               	lock
               	addq	%rcx, (%rdx)
               	lock
               	subq	$0x1, (%rdx)
               	movq	<rip>, %rax # <addr>
               	movabsq	$-0x12a05f1fe, %r11     # imm = 0xFFFFFFFED5FA0E02
               	cmpq	%r11, %rax
               	je	<addr>
               	movl	$0x8f, %eax
               	retq
               	movq	%r8, <rip> # <addr>
               	lock
               	andq	$0xe, (%rdx)
               	lock
               	orq	$0x1, (%rdx)
               	lock
               	xorq	%rcx, (%rdx)
               	cmpq	$0x2, <rip> # <addr>
               	je	<addr>
               	movl	$0x8f, %eax
               	retq
               	movq	%r8, <rip> # <addr>
               	movl	$0x5, %r9d
               	movq	%r9, %r10
               	xchgq	%r10, (%rdx)
               	cmpq	$0x5, <rip> # <addr>
               	je	<addr>
               	movl	$0x8f, %eax
               	retq
               	movq	%r8, <rip> # <addr>
               	movq	%rcx, %rax
               	lock
               	xaddq	%rax, (%rdx)
               	movabsq	$-0x12a05f200, %r11     # imm = 0xFFFFFFFED5FA0E00
               	cmpq	%r11, %rax
               	jne	<addr>
               	movq	<rip>, %rax # <addr>
               	movabsq	$-0x12a05f1fd, %r11     # imm = 0xFFFFFFFED5FA0E03
               	cmpq	%r11, %rax
               	je	<addr>
               	movl	$0x8f, %eax
               	retq
               	leaq	<rip>, %rax # <addr>
               	movabsq	$-0x12a05f200, %rdx     # imm = 0xFFFFFFFED5FA0E00
               	movq	%rdx, <rip> # <addr>
               	negq	%rcx
               	lock
               	xaddq	%rcx, (%rax)
               	movabsq	$-0x12a05f200, %r11     # imm = 0xFFFFFFFED5FA0E00
               	movq	%rcx, %rax
               	cmpq	%r11, %rcx
               	jne	<addr>
               	movq	<rip>, %rax # <addr>
               	movabsq	$-0x12a05f203, %r11     # imm = 0xFFFFFFFED5FA0DFD
               	cmpq	%r11, %rax
               	je	<addr>
               	movl	$0x8f, %eax
               	retq
               	leaq	<rip>, %rcx # <addr>
               	movq	%rdx, <rip> # <addr>
               	movl	$0x6, %edi
               	movq	(%rcx), %rax
               	movq	%rax, %r10
               	andq	%rdi, %r10
               	lock
               	cmpxchgq	%r10, (%rcx)
               	jne	<addr>
               	movabsq	$-0x12a05f200, %r11     # imm = 0xFFFFFFFED5FA0E00
               	cmpq	%r11, %rax
               	jne	<addr>
               	cmpq	$0x0, <rip> # <addr>
               	je	<addr>
               	movl	$0x8f, %eax
               	retq
               	leaq	<rip>, %rcx # <addr>
               	movq	%rdx, <rip> # <addr>
               	movq	(%rcx), %rax
               	movq	%rax, %r10
               	orq	%rdi, %r10
               	lock
               	cmpxchgq	%r10, (%rcx)
               	jne	<addr>
               	movabsq	$-0x12a05f200, %r11     # imm = 0xFFFFFFFED5FA0E00
               	cmpq	%r11, %rax
               	jne	<addr>
               	movq	<rip>, %rax # <addr>
               	movabsq	$-0x12a05f1fa, %r11     # imm = 0xFFFFFFFED5FA0E06
               	cmpq	%r11, %rax
               	je	<addr>
               	movl	$0x8f, %eax
               	retq
               	leaq	<rip>, %rdx # <addr>
               	movabsq	$-0x12a05f200, %rcx     # imm = 0xFFFFFFFED5FA0E00
               	movq	%rcx, <rip> # <addr>
               	movq	(%rdx), %rax
               	movq	%rax, %r10
               	xorq	%rdi, %r10
               	lock
               	cmpxchgq	%r10, (%rdx)
               	jne	<addr>
               	movabsq	$-0x12a05f200, %r11     # imm = 0xFFFFFFFED5FA0E00
               	cmpq	%r11, %rax
               	jne	<addr>
               	movq	<rip>, %rax # <addr>
               	movabsq	$-0x12a05f1fa, %r11     # imm = 0xFFFFFFFED5FA0E06
               	cmpq	%r11, %rax
               	je	<addr>
               	movl	$0x8f, %eax
               	retq
               	leaq	<rip>, %rax # <addr>
               	movq	%rcx, <rip> # <addr>
               	movq	%rsi, %rdx
               	xchgq	%rdx, (%rax)
               	movabsq	$-0x12a05f200, %r11     # imm = 0xFFFFFFFED5FA0E00
               	movq	%rdx, %rax
               	cmpq	%r11, %rdx
               	jne	<addr>
               	cmpq	$0x9, <rip> # <addr>
               	je	<addr>
               	movl	$0x8f, %eax
               	retq
               	leaq	<rip>, %rax # <addr>
               	movq	%rcx, <rip> # <addr>
               	movl	$0x3, %edx
               	movq	%rdx, %rdi
               	lock
               	xaddq	%rdi, (%rax)
               	leaq	0x3(%rdi), %rax
               	movabsq	$-0x12a05f1fd, %r11     # imm = 0xFFFFFFFED5FA0E03
               	cmpq	%r11, %rax
               	jne	<addr>
               	movq	<rip>, %rax # <addr>
               	movabsq	$-0x12a05f1fd, %r11     # imm = 0xFFFFFFFED5FA0E03
               	cmpq	%r11, %rax
               	je	<addr>
               	movl	$0x8f, %eax
               	retq
               	leaq	<rip>, %rax # <addr>
               	movq	%rcx, <rip> # <addr>
               	movq	%rdx, %rcx
               	negq	%rcx
               	lock
               	xaddq	%rcx, (%rax)
               	leaq	-0x3(%rcx), %rax
               	movabsq	$-0x12a05f203, %r11     # imm = 0xFFFFFFFED5FA0DFD
               	cmpq	%r11, %rax
               	jne	<addr>
               	movq	<rip>, %rax # <addr>
               	movabsq	$-0x12a05f203, %r11     # imm = 0xFFFFFFFED5FA0DFD
               	cmpq	%r11, %rax
               	je	<addr>
               	movl	$0x8f, %eax
               	retq
               	leaq	<rip>, %r8 # <addr>
               	movabsq	$-0x12a05f200, %rcx     # imm = 0xFFFFFFFED5FA0E00
               	movq	%rcx, <rip> # <addr>
               	movl	$0x6, %edi
               	movq	(%r8), %rax
               	movq	%rax, %r10
               	andq	%rdi, %r10
               	lock
               	cmpxchgq	%r10, (%r8)
               	jne	<addr>
               	andl	%edi, %eax
               	testl	%eax, %eax
               	jne	<addr>
               	cmpq	$0x0, <rip> # <addr>
               	je	<addr>
               	movl	$0x8f, %eax
               	retq
               	leaq	<rip>, %rdi # <addr>
               	movq	%rcx, <rip> # <addr>
               	movl	$0x6, %ecx
               	movq	(%rdi), %rax
               	movq	%rax, %r10
               	orq	%rcx, %r10
               	lock
               	cmpxchgq	%r10, (%rdi)
               	jne	<addr>
               	orq	%rcx, %rax
               	movabsq	$-0x12a05f1fa, %r11     # imm = 0xFFFFFFFED5FA0E06
               	cmpq	%r11, %rax
               	jne	<addr>
               	movq	<rip>, %rax # <addr>
               	movabsq	$-0x12a05f1fa, %r11     # imm = 0xFFFFFFFED5FA0E06
               	cmpq	%r11, %rax
               	je	<addr>
               	movl	$0x8f, %eax
               	retq
               	leaq	<rip>, %rdi # <addr>
               	movabsq	$-0x12a05f200, %rax     # imm = 0xFFFFFFFED5FA0E00
               	movq	%rax, <rip> # <addr>
               	movq	(%rdi), %rax
               	movq	%rax, %r10
               	xorq	%rcx, %r10
               	lock
               	cmpxchgq	%r10, (%rdi)
               	jne	<addr>
               	xorq	%rcx, %rax
               	movabsq	$-0x12a05f1fa, %r11     # imm = 0xFFFFFFFED5FA0E06
               	cmpq	%r11, %rax
               	jne	<addr>
               	movq	<rip>, %rax # <addr>
               	movabsq	$-0x12a05f1fa, %r11     # imm = 0xFFFFFFFED5FA0E06
               	cmpq	%r11, %rax
               	je	<addr>
               	movl	$0x8f, %eax
               	retq
               	leaq	<rip>, %rcx # <addr>
               	movabsq	$-0x12a05f200, %rdi     # imm = 0xFFFFFFFED5FA0E00
               	movq	%rdi, <rip> # <addr>
               	lock
               	addq	%rdx, (%rcx)
               	lock
               	subq	$0x1, (%rcx)
               	movq	<rip>, %rax # <addr>
               	movabsq	$-0x12a05f1fe, %r11     # imm = 0xFFFFFFFED5FA0E02
               	cmpq	%r11, %rax
               	je	<addr>
               	movl	$0x8f, %eax
               	retq
               	movq	%rdi, <rip> # <addr>
               	lock
               	andq	$0xe, (%rcx)
               	lock
               	orq	$0x1, (%rcx)
               	movl	$0x3, %edx
               	lock
               	xorq	%rdx, (%rcx)
               	cmpq	$0x2, <rip> # <addr>
               	je	<addr>
               	movl	$0x8f, %eax
               	retq
               	movq	%rdi, <rip> # <addr>
               	movq	%r9, %r10
               	xchgq	%r10, (%rcx)
               	cmpq	$0x5, <rip> # <addr>
               	je	<addr>
               	movl	$0x8f, %eax
               	retq
               	movabsq	$-0x12a05f200, %rax     # imm = 0xFFFFFFFED5FA0E00
               	movq	%rax, <rip> # <addr>
               	lock
               	xaddq	%rdx, (%rcx)
               	movabsq	$-0x12a05f200, %r11     # imm = 0xFFFFFFFED5FA0E00
               	movq	%rdx, %rcx
               	cmpq	%r11, %rdx
               	jne	<addr>
               	movq	<rip>, %rcx # <addr>
               	movabsq	$-0x12a05f1fd, %r11     # imm = 0xFFFFFFFED5FA0E03
               	cmpq	%r11, %rcx
               	je	<addr>
               	movl	$0x8f, %eax
               	retq
               	leaq	<rip>, %rdx # <addr>
               	movq	%rax, <rip> # <addr>
               	movl	$0x3, %ecx
               	movq	%rcx, %rdi
               	negq	%rdi
               	lock
               	xaddq	%rdi, (%rdx)
               	movabsq	$-0x12a05f200, %r11     # imm = 0xFFFFFFFED5FA0E00
               	movq	%rdi, %rdx
               	cmpq	%r11, %rdi
               	jne	<addr>
               	movq	<rip>, %rdx # <addr>
               	movabsq	$-0x12a05f203, %r11     # imm = 0xFFFFFFFED5FA0DFD
               	cmpq	%r11, %rdx
               	je	<addr>
               	movl	$0x8f, %eax
               	retq
               	leaq	<rip>, %rdi # <addr>
               	movq	%rax, <rip> # <addr>
               	movl	$0x6, %edx
               	movq	(%rdi), %rax
               	movq	%rax, %r10
               	andq	%rdx, %r10
               	lock
               	cmpxchgq	%r10, (%rdi)
               	jne	<addr>
               	movabsq	$-0x12a05f200, %r11     # imm = 0xFFFFFFFED5FA0E00
               	cmpq	%r11, %rax
               	jne	<addr>
               	cmpq	$0x0, <rip> # <addr>
               	je	<addr>
               	movl	$0x8f, %eax
               	retq
               	leaq	<rip>, %rdi # <addr>
               	movabsq	$-0x12a05f200, %rax     # imm = 0xFFFFFFFED5FA0E00
               	movq	%rax, <rip> # <addr>
               	movq	(%rdi), %rax
               	movq	%rax, %r10
               	orq	%rdx, %r10
               	lock
               	cmpxchgq	%r10, (%rdi)
               	jne	<addr>
               	movabsq	$-0x12a05f200, %r11     # imm = 0xFFFFFFFED5FA0E00
               	cmpq	%r11, %rax
               	jne	<addr>
               	movq	<rip>, %rax # <addr>
               	movabsq	$-0x12a05f1fa, %r11     # imm = 0xFFFFFFFED5FA0E06
               	cmpq	%r11, %rax
               	je	<addr>
               	movl	$0x8f, %eax
               	retq
               	leaq	<rip>, %rdi # <addr>
               	movabsq	$-0x12a05f200, %rdx     # imm = 0xFFFFFFFED5FA0E00
               	movq	%rdx, <rip> # <addr>
               	movl	$0x6, %r8d
               	movq	(%rdi), %rax
               	movq	%rax, %r10
               	xorq	%r8, %r10
               	lock
               	cmpxchgq	%r10, (%rdi)
               	jne	<addr>
               	movabsq	$-0x12a05f200, %r11     # imm = 0xFFFFFFFED5FA0E00
               	cmpq	%r11, %rax
               	jne	<addr>
               	movq	<rip>, %rax # <addr>
               	movabsq	$-0x12a05f1fa, %r11     # imm = 0xFFFFFFFED5FA0E06
               	cmpq	%r11, %rax
               	je	<addr>
               	movl	$0x8f, %eax
               	retq
               	leaq	<rip>, %rax # <addr>
               	movq	%rdx, <rip> # <addr>
               	movq	%rsi, %rdx
               	xchgq	%rdx, (%rax)
               	movabsq	$-0x12a05f200, %r11     # imm = 0xFFFFFFFED5FA0E00
               	movq	%rdx, %rax
               	cmpq	%r11, %rdx
               	jne	<addr>
               	cmpq	$0x9, <rip> # <addr>
               	je	<addr>
               	movl	$0x8f, %eax
               	retq
               	leaq	<rip>, %rdx # <addr>
               	movabsq	$-0x12a05f200, %rax     # imm = 0xFFFFFFFED5FA0E00
               	movq	%rax, <rip> # <addr>
               	lock
               	xaddq	%rcx, (%rdx)
               	addq	$0x3, %rcx
               	movabsq	$-0x12a05f1fd, %r11     # imm = 0xFFFFFFFED5FA0E03
               	cmpq	%r11, %rcx
               	jne	<addr>
               	movq	<rip>, %rcx # <addr>
               	movabsq	$-0x12a05f1fd, %r11     # imm = 0xFFFFFFFED5FA0E03
               	cmpq	%r11, %rcx
               	je	<addr>
               	movl	$0x8f, %eax
               	retq
               	leaq	<rip>, %rcx # <addr>
               	movq	%rax, <rip> # <addr>
               	movl	$0x3, %edx
               	movq	%rdx, %rdi
               	negq	%rdi
               	lock
               	xaddq	%rdi, (%rcx)
               	leaq	-0x3(%rdi), %rcx
               	movabsq	$-0x12a05f203, %r11     # imm = 0xFFFFFFFED5FA0DFD
               	cmpq	%r11, %rcx
               	jne	<addr>
               	movq	<rip>, %rcx # <addr>
               	movabsq	$-0x12a05f203, %r11     # imm = 0xFFFFFFFED5FA0DFD
               	cmpq	%r11, %rcx
               	je	<addr>
               	movl	$0x8f, %eax
               	retq
               	leaq	<rip>, %rdi # <addr>
               	movq	%rax, <rip> # <addr>
               	movl	$0x6, %ecx
               	movq	(%rdi), %rax
               	movq	%rax, %r10
               	andq	%rcx, %r10
               	lock
               	cmpxchgq	%r10, (%rdi)
               	jne	<addr>
               	andl	%ecx, %eax
               	testl	%eax, %eax
               	jne	<addr>
               	cmpq	$0x0, <rip> # <addr>
               	je	<addr>
               	movl	$0x8f, %eax
               	retq
               	leaq	<rip>, %rdi # <addr>
               	movabsq	$-0x12a05f200, %rax     # imm = 0xFFFFFFFED5FA0E00
               	movq	%rax, <rip> # <addr>
               	movq	(%rdi), %rax
               	movq	%rax, %r10
               	orq	%rcx, %r10
               	lock
               	cmpxchgq	%r10, (%rdi)
               	jne	<addr>
               	orq	%rcx, %rax
               	movabsq	$-0x12a05f1fa, %r11     # imm = 0xFFFFFFFED5FA0E06
               	cmpq	%r11, %rax
               	jne	<addr>
               	movq	<rip>, %rax # <addr>
               	movabsq	$-0x12a05f1fa, %r11     # imm = 0xFFFFFFFED5FA0E06
               	cmpq	%r11, %rax
               	je	<addr>
               	movl	$0x8f, %eax
               	retq
               	leaq	<rip>, %r8 # <addr>
               	movabsq	$-0x12a05f200, %rcx     # imm = 0xFFFFFFFED5FA0E00
               	movq	%rcx, <rip> # <addr>
               	movl	$0x6, %edi
               	movq	(%r8), %rax
               	movq	%rax, %r10
               	xorq	%rdi, %r10
               	lock
               	cmpxchgq	%r10, (%r8)
               	jne	<addr>
               	xorq	%rdi, %rax
               	movabsq	$-0x12a05f1fa, %r11     # imm = 0xFFFFFFFED5FA0E06
               	cmpq	%r11, %rax
               	jne	<addr>
               	movq	<rip>, %rax # <addr>
               	movabsq	$-0x12a05f1fa, %r11     # imm = 0xFFFFFFFED5FA0E06
               	cmpq	%r11, %rax
               	je	<addr>
               	movl	$0x8f, %eax
               	retq
               	leaq	<rip>, %rdi # <addr>
               	movq	%rcx, <rip> # <addr>
               	lock
               	addq	%rdx, (%rdi)
               	lock
               	subq	$0x1, (%rdi)
               	movq	<rip>, %rax # <addr>
               	movabsq	$-0x12a05f1fe, %r11     # imm = 0xFFFFFFFED5FA0E02
               	cmpq	%r11, %rax
               	je	<addr>
               	movl	$0x8f, %eax
               	retq
               	movabsq	$-0x12a05f200, %rcx     # imm = 0xFFFFFFFED5FA0E00
               	movq	%rcx, <rip> # <addr>
               	lock
               	andq	$0xe, (%rdi)
               	lock
               	orq	$0x1, (%rdi)
               	lock
               	xorq	%rdx, (%rdi)
               	cmpq	$0x2, <rip> # <addr>
               	je	<addr>
               	movl	$0x8f, %eax
               	retq
               	movq	%rcx, <rip> # <addr>
               	movq	%r9, %r10
               	xchgq	%r10, (%rdi)
               	cmpq	$0x5, <rip> # <addr>
               	je	<addr>
               	movl	$0x8f, %eax
               	retq
               	movq	%rcx, <rip> # <addr>
               	movq	%rcx, %rax
               	lock
               	cmpxchgq	%rsi, (%rdi)
               	cmpq	%rcx, %rax
               	jne	<addr>
               	cmpq	$0x9, <rip> # <addr>
               	jne	<addr>
               	movq	%rcx, <rip> # <addr>
               	movabsq	$-0x12a05f1ff, %rdx     # imm = 0xFFFFFFFED5FA0E01
               	movq	%rdx, %rax
               	lock
               	cmpxchgq	%rsi, (%rdi)
               	cmpq	%rdx, %rax
               	jne	<addr>
               	movl	$0x8f, %eax
               	retq
               	movq	<rip>, %rdi # <addr>
               	movabsq	$-0x12a05f200, %r11     # imm = 0xFFFFFFFED5FA0E00
               	cmpq	%r11, %rdi
               	jne	<addr>
               	movabsq	$-0x12a05f200, %r11     # imm = 0xFFFFFFFED5FA0E00
               	cmpq	%r11, %rax
               	jne	<addr>
               	leaq	<rip>, %rdi # <addr>
               	movq	%rcx, <rip> # <addr>
               	movq	%rdx, %rax
               	lock
               	cmpxchgq	%rsi, (%rdi)
               	cmpq	%rdx, %rax
               	jne	<addr>
               	movl	$0x8f, %eax
               	retq
               	movq	<rip>, %rdi # <addr>
               	movabsq	$-0x12a05f200, %r11     # imm = 0xFFFFFFFED5FA0E00
               	cmpq	%r11, %rdi
               	jne	<addr>
               	movabsq	$-0x12a05f200, %r11     # imm = 0xFFFFFFFED5FA0E00
               	cmpq	%r11, %rax
               	jne	<addr>
               	leaq	<rip>, %rdi # <addr>
               	movq	%rcx, <rip> # <addr>
               	movq	%rcx, <rip> # <addr>
               	movq	%rcx, %rax
               	lock
               	cmpxchgq	%rsi, (%rdi)
               	cmpq	%rcx, %rax
               	jne	<addr>
               	cmpq	$0x9, <rip> # <addr>
               	jne	<addr>
               	movq	<rip>, %rax # <addr>
               	movabsq	$-0x12a05f200, %r11     # imm = 0xFFFFFFFED5FA0E00
               	cmpq	%r11, %rax
               	je	<addr>
               	movl	$0x8f, %eax
               	retq
               	leaq	<rip>, %rdi # <addr>
               	movq	%rcx, <rip> # <addr>
               	movq	%rdx, <rip> # <addr>
               	movq	%rdx, %rax
               	lock
               	cmpxchgq	%rsi, (%rdi)
               	cmpq	%rdx, %rax
               	sete	%dil
               	movzbq	%dil, %rdi
               	testq	%rdi, %rdi
               	je	<addr>
               	testl	%edi, %edi
               	jne	<addr>
               	movq	<rip>, %rax # <addr>
               	movabsq	$-0x12a05f200, %r11     # imm = 0xFFFFFFFED5FA0E00
               	cmpq	%r11, %rax
               	jne	<addr>
               	movq	<rip>, %rax # <addr>
               	movabsq	$-0x12a05f200, %r11     # imm = 0xFFFFFFFED5FA0E00
               	cmpq	%r11, %rax
               	je	<addr>
               	movl	$0x8f, %eax
               	retq
               	leaq	<rip>, %rdi # <addr>
               	movq	%rcx, <rip> # <addr>
               	movq	%rcx, %rax
               	lock
               	cmpxchgq	%rsi, (%rdi)
               	cmpq	%rcx, %rax
               	jne	<addr>
               	cmpq	$0x9, <rip> # <addr>
               	jne	<addr>
               	movq	%rcx, <rip> # <addr>
               	movq	%rdx, %rax
               	lock
               	cmpxchgq	%rsi, (%rdi)
               	cmpq	%rdx, %rax
               	jne	<addr>
               	movl	$0x8f, %eax
               	retq
               	movq	<rip>, %rdi # <addr>
               	movabsq	$-0x12a05f200, %r11     # imm = 0xFFFFFFFED5FA0E00
               	cmpq	%r11, %rdi
               	jne	<addr>
               	movabsq	$-0x12a05f200, %r11     # imm = 0xFFFFFFFED5FA0E00
               	cmpq	%r11, %rax
               	jne	<addr>
               	leaq	<rip>, %rdi # <addr>
               	movq	%rcx, <rip> # <addr>
               	movq	%rdx, %rax
               	lock
               	cmpxchgq	%rsi, (%rdi)
               	cmpq	%rdx, %rax
               	jne	<addr>
               	movl	$0x8f, %eax
               	retq
               	movq	<rip>, %rdi # <addr>
               	movabsq	$-0x12a05f200, %r11     # imm = 0xFFFFFFFED5FA0E00
               	cmpq	%r11, %rdi
               	jne	<addr>
               	movabsq	$-0x12a05f200, %r11     # imm = 0xFFFFFFFED5FA0E00
               	cmpq	%r11, %rax
               	jne	<addr>
               	leaq	<rip>, %rdi # <addr>
               	movq	%rcx, <rip> # <addr>
               	movq	%rcx, <rip> # <addr>
               	movq	%rcx, %rax
               	lock
               	cmpxchgq	%rsi, (%rdi)
               	cmpq	%rcx, %rax
               	jne	<addr>
               	cmpq	$0x9, <rip> # <addr>
               	jne	<addr>
               	movq	<rip>, %rax # <addr>
               	movabsq	$-0x12a05f200, %r11     # imm = 0xFFFFFFFED5FA0E00
               	cmpq	%r11, %rax
               	je	<addr>
               	movl	$0x8f, %eax
               	retq
               	leaq	<rip>, %rdi # <addr>
               	movq	%rcx, <rip> # <addr>
               	movq	%rdx, <rip> # <addr>
               	movq	%rdx, %rax
               	lock
               	cmpxchgq	%rsi, (%rdi)
               	cmpq	%rdx, %rax
               	sete	%dil
               	movzbq	%dil, %rdi
               	testq	%rdi, %rdi
               	je	<addr>
               	testl	%edi, %edi
               	jne	<addr>
               	movq	<rip>, %rax # <addr>
               	movabsq	$-0x12a05f200, %r11     # imm = 0xFFFFFFFED5FA0E00
               	cmpq	%r11, %rax
               	jne	<addr>
               	movq	<rip>, %rax # <addr>
               	movabsq	$-0x12a05f200, %r11     # imm = 0xFFFFFFFED5FA0E00
               	cmpq	%r11, %rax
               	je	<addr>
               	movl	$0x8f, %eax
               	retq
               	leaq	<rip>, %rdi # <addr>
               	movq	%rcx, <rip> # <addr>
               	movq	%rcx, %rax
               	lock
               	cmpxchgq	%rsi, (%rdi)
               	cmpq	%rcx, %rax
               	jne	<addr>
               	cmpq	$0x9, <rip> # <addr>
               	jne	<addr>
               	movq	%rcx, <rip> # <addr>
               	movq	%rdx, %rax
               	lock
               	cmpxchgq	%rsi, (%rdi)
               	cmpq	%rdx, %rax
               	jne	<addr>
               	movl	$0x8f, %eax
               	retq
               	movq	<rip>, %rdi # <addr>
               	movabsq	$-0x12a05f200, %r11     # imm = 0xFFFFFFFED5FA0E00
               	cmpq	%r11, %rdi
               	jne	<addr>
               	movabsq	$-0x12a05f200, %r11     # imm = 0xFFFFFFFED5FA0E00
               	cmpq	%r11, %rax
               	jne	<addr>
               	leaq	<rip>, %rdi # <addr>
               	movq	%rcx, <rip> # <addr>
               	movq	%rdx, %rax
               	lock
               	cmpxchgq	%rsi, (%rdi)
               	cmpq	%rdx, %rax
               	jne	<addr>
               	movl	$0x8f, %eax
               	retq
               	movq	<rip>, %rdi # <addr>
               	movabsq	$-0x12a05f200, %r11     # imm = 0xFFFFFFFED5FA0E00
               	cmpq	%r11, %rdi
               	jne	<addr>
               	movabsq	$-0x12a05f200, %r11     # imm = 0xFFFFFFFED5FA0E00
               	cmpq	%r11, %rax
               	jne	<addr>
               	leaq	<rip>, %rdi # <addr>
               	movq	%rcx, <rip> # <addr>
               	movq	%rcx, <rip> # <addr>
               	movq	%rcx, %rax
               	lock
               	cmpxchgq	%rsi, (%rdi)
               	cmpq	%rcx, %rax
               	jne	<addr>
               	cmpq	$0x9, <rip> # <addr>
               	jne	<addr>
               	movq	<rip>, %rax # <addr>
               	movabsq	$-0x12a05f200, %r11     # imm = 0xFFFFFFFED5FA0E00
               	cmpq	%r11, %rax
               	je	<addr>
               	movl	$0x8f, %eax
               	retq
               	leaq	<rip>, %rdi # <addr>
               	movq	%rcx, <rip> # <addr>
               	movq	%rdx, <rip> # <addr>
               	movq	%rdx, %rax
               	lock
               	cmpxchgq	%rsi, (%rdi)
               	cmpq	%rdx, %rax
               	sete	%dil
               	movzbq	%dil, %rdi
               	testq	%rdi, %rdi
               	je	<addr>
               	testl	%edi, %edi
               	jne	<addr>
               	movq	<rip>, %rax # <addr>
               	movabsq	$-0x12a05f200, %r11     # imm = 0xFFFFFFFED5FA0E00
               	cmpq	%r11, %rax
               	jne	<addr>
               	movq	<rip>, %rax # <addr>
               	movabsq	$-0x12a05f200, %r11     # imm = 0xFFFFFFFED5FA0E00
               	cmpq	%r11, %rax
               	je	<addr>
               	movl	$0x8f, %eax
               	retq
               	leaq	<rip>, %rdi # <addr>
               	movq	%rcx, <rip> # <addr>
               	movq	%rcx, %rax
               	lock
               	cmpxchgq	%rsi, (%rdi)
               	cmpq	%rcx, %rax
               	jne	<addr>
               	cmpq	$0x9, <rip> # <addr>
               	jne	<addr>
               	movq	%rcx, <rip> # <addr>
               	movq	%rdx, %rax
               	lock
               	cmpxchgq	%rsi, (%rdi)
               	cmpq	%rdx, %rax
               	jne	<addr>
               	movl	$0x8f, %eax
               	retq
               	movq	<rip>, %rdi # <addr>
               	movabsq	$-0x12a05f200, %r11     # imm = 0xFFFFFFFED5FA0E00
               	cmpq	%r11, %rdi
               	jne	<addr>
               	movabsq	$-0x12a05f200, %r11     # imm = 0xFFFFFFFED5FA0E00
               	cmpq	%r11, %rax
               	jne	<addr>
               	leaq	<rip>, %rdi # <addr>
               	movq	%rcx, <rip> # <addr>
               	movq	%rdx, %rax
               	lock
               	cmpxchgq	%rsi, (%rdi)
               	cmpq	%rdx, %rax
               	jne	<addr>
               	movl	$0x8f, %eax
               	retq
               	movq	<rip>, %rdi # <addr>
               	movabsq	$-0x12a05f200, %r11     # imm = 0xFFFFFFFED5FA0E00
               	cmpq	%r11, %rdi
               	jne	<addr>
               	movabsq	$-0x12a05f200, %r11     # imm = 0xFFFFFFFED5FA0E00
               	cmpq	%r11, %rax
               	jne	<addr>
               	leaq	<rip>, %rdi # <addr>
               	movq	%rcx, <rip> # <addr>
               	movq	%rcx, <rip> # <addr>
               	movq	%rcx, %rax
               	lock
               	cmpxchgq	%rsi, (%rdi)
               	cmpq	%rcx, %rax
               	jne	<addr>
               	cmpq	$0x9, <rip> # <addr>
               	jne	<addr>
               	movq	<rip>, %rax # <addr>
               	movabsq	$-0x12a05f200, %r11     # imm = 0xFFFFFFFED5FA0E00
               	cmpq	%r11, %rax
               	je	<addr>
               	movl	$0x8f, %eax
               	retq
               	leaq	<rip>, %rdi # <addr>
               	movq	%rcx, <rip> # <addr>
               	movq	%rdx, <rip> # <addr>
               	movq	%rdx, %rax
               	lock
               	cmpxchgq	%rsi, (%rdi)
               	cmpq	%rdx, %rax
               	sete	%dil
               	movzbq	%dil, %rdi
               	testq	%rdi, %rdi
               	je	<addr>
               	testl	%edi, %edi
               	jne	<addr>
               	movq	<rip>, %rax # <addr>
               	movabsq	$-0x12a05f200, %r11     # imm = 0xFFFFFFFED5FA0E00
               	cmpq	%r11, %rax
               	jne	<addr>
               	movq	<rip>, %rax # <addr>
               	movabsq	$-0x12a05f200, %r11     # imm = 0xFFFFFFFED5FA0E00
               	cmpq	%r11, %rax
               	je	<addr>
               	movl	$0x8f, %eax
               	retq
               	leaq	<rip>, %rdi # <addr>
               	movq	%rcx, <rip> # <addr>
               	movq	%rcx, %rax
               	lock
               	cmpxchgq	%rsi, (%rdi)
               	cmpq	%rcx, %rax
               	jne	<addr>
               	cmpq	$0x9, <rip> # <addr>
               	jne	<addr>
               	movq	%rcx, <rip> # <addr>
               	movq	%rdx, %rax
               	lock
               	cmpxchgq	%rsi, (%rdi)
               	cmpq	%rdx, %rax
               	jne	<addr>
               	movl	$0x8f, %eax
               	retq
               	movq	<rip>, %rdi # <addr>
               	movabsq	$-0x12a05f200, %r11     # imm = 0xFFFFFFFED5FA0E00
               	cmpq	%r11, %rdi
               	jne	<addr>
               	movabsq	$-0x12a05f200, %r11     # imm = 0xFFFFFFFED5FA0E00
               	cmpq	%r11, %rax
               	jne	<addr>
               	leaq	<rip>, %rdi # <addr>
               	movq	%rcx, <rip> # <addr>
               	movq	%rdx, %rax
               	lock
               	cmpxchgq	%rsi, (%rdi)
               	cmpq	%rdx, %rax
               	jne	<addr>
               	movl	$0x8f, %eax
               	retq
               	movq	<rip>, %rdi # <addr>
               	movabsq	$-0x12a05f200, %r11     # imm = 0xFFFFFFFED5FA0E00
               	cmpq	%r11, %rdi
               	jne	<addr>
               	movabsq	$-0x12a05f200, %r11     # imm = 0xFFFFFFFED5FA0E00
               	cmpq	%r11, %rax
               	jne	<addr>
               	leaq	<rip>, %rdi # <addr>
               	movq	%rcx, <rip> # <addr>
               	movq	%rcx, <rip> # <addr>
               	movq	%rcx, %rax
               	lock
               	cmpxchgq	%rsi, (%rdi)
               	cmpq	%rcx, %rax
               	jne	<addr>
               	cmpq	$0x9, <rip> # <addr>
               	jne	<addr>
               	movq	<rip>, %rax # <addr>
               	movabsq	$-0x12a05f200, %r11     # imm = 0xFFFFFFFED5FA0E00
               	cmpq	%r11, %rax
               	je	<addr>
               	movl	$0x8f, %eax
               	retq
               	leaq	<rip>, %rdi # <addr>
               	movq	%rcx, <rip> # <addr>
               	movq	%rdx, <rip> # <addr>
               	movq	%rdx, %rax
               	lock
               	cmpxchgq	%rsi, (%rdi)
               	cmpq	%rdx, %rax
               	sete	%dil
               	movzbq	%dil, %rdi
               	testq	%rdi, %rdi
               	je	<addr>
               	testl	%edi, %edi
               	jne	<addr>
               	movq	<rip>, %rax # <addr>
               	movabsq	$-0x12a05f200, %r11     # imm = 0xFFFFFFFED5FA0E00
               	cmpq	%r11, %rax
               	jne	<addr>
               	movq	<rip>, %rax # <addr>
               	movabsq	$-0x12a05f200, %r11     # imm = 0xFFFFFFFED5FA0E00
               	cmpq	%r11, %rax
               	je	<addr>
               	movl	$0x8f, %eax
               	retq
               	leaq	<rip>, %rdi # <addr>
               	movq	%rcx, <rip> # <addr>
               	movq	%rcx, %rax
               	lock
               	cmpxchgq	%rsi, (%rdi)
               	cmpq	%rcx, %rax
               	jne	<addr>
               	cmpq	$0x9, <rip> # <addr>
               	jne	<addr>
               	movq	%rcx, <rip> # <addr>
               	movq	%rdx, %rax
               	lock
               	cmpxchgq	%rsi, (%rdi)
               	cmpq	%rdx, %rax
               	jne	<addr>
               	movl	$0x8f, %eax
               	retq
               	movq	<rip>, %rdi # <addr>
               	movabsq	$-0x12a05f200, %r11     # imm = 0xFFFFFFFED5FA0E00
               	cmpq	%r11, %rdi
               	jne	<addr>
               	movabsq	$-0x12a05f200, %r11     # imm = 0xFFFFFFFED5FA0E00
               	cmpq	%r11, %rax
               	jne	<addr>
               	leaq	<rip>, %rdi # <addr>
               	movq	%rcx, <rip> # <addr>
               	movq	%rdx, %rax
               	lock
               	cmpxchgq	%rsi, (%rdi)
               	cmpq	%rdx, %rax
               	jne	<addr>
               	movl	$0x8f, %eax
               	retq
               	movq	<rip>, %rdi # <addr>
               	movabsq	$-0x12a05f200, %r11     # imm = 0xFFFFFFFED5FA0E00
               	cmpq	%r11, %rdi
               	jne	<addr>
               	movabsq	$-0x12a05f200, %r11     # imm = 0xFFFFFFFED5FA0E00
               	cmpq	%r11, %rax
               	jne	<addr>
               	leaq	<rip>, %rdi # <addr>
               	movq	%rcx, <rip> # <addr>
               	movq	%rcx, <rip> # <addr>
               	movq	%rcx, %rax
               	lock
               	cmpxchgq	%rsi, (%rdi)
               	cmpq	%rcx, %rax
               	jne	<addr>
               	cmpq	$0x9, <rip> # <addr>
               	jne	<addr>
               	movq	<rip>, %rax # <addr>
               	movabsq	$-0x12a05f200, %r11     # imm = 0xFFFFFFFED5FA0E00
               	cmpq	%r11, %rax
               	je	<addr>
               	movl	$0x8f, %eax
               	retq
               	leaq	<rip>, %rdi # <addr>
               	movq	%rcx, <rip> # <addr>
               	movq	%rdx, <rip> # <addr>
               	movq	%rdx, %rax
               	lock
               	cmpxchgq	%rsi, (%rdi)
               	cmpq	%rdx, %rax
               	sete	%dil
               	movzbq	%dil, %rdi
               	testq	%rdi, %rdi
               	je	<addr>
               	testl	%edi, %edi
               	jne	<addr>
               	movq	<rip>, %rax # <addr>
               	movabsq	$-0x12a05f200, %r11     # imm = 0xFFFFFFFED5FA0E00
               	cmpq	%r11, %rax
               	jne	<addr>
               	movq	<rip>, %rax # <addr>
               	movabsq	$-0x12a05f200, %r11     # imm = 0xFFFFFFFED5FA0E00
               	cmpq	%r11, %rax
               	je	<addr>
               	movl	$0x8f, %eax
               	retq
               	leaq	<rip>, %rdi # <addr>
               	movq	%rcx, <rip> # <addr>
               	movq	%rcx, %rax
               	lock
               	cmpxchgq	%rsi, (%rdi)
               	cmpq	%rcx, %rax
               	jne	<addr>
               	cmpq	$0x9, <rip> # <addr>
               	jne	<addr>
               	movq	%rcx, <rip> # <addr>
               	movq	%rdx, %rax
               	lock
               	cmpxchgq	%rsi, (%rdi)
               	cmpq	%rdx, %rax
               	jne	<addr>
               	movl	$0x8f, %eax
               	retq
               	movq	<rip>, %rdi # <addr>
               	movabsq	$-0x12a05f200, %r11     # imm = 0xFFFFFFFED5FA0E00
               	cmpq	%r11, %rdi
               	jne	<addr>
               	movabsq	$-0x12a05f200, %r11     # imm = 0xFFFFFFFED5FA0E00
               	cmpq	%r11, %rax
               	jne	<addr>
               	leaq	<rip>, %rdi # <addr>
               	movq	%rcx, <rip> # <addr>
               	movq	%rdx, %rax
               	lock
               	cmpxchgq	%rsi, (%rdi)
               	cmpq	%rdx, %rax
               	jne	<addr>
               	movl	$0x8f, %eax
               	retq
               	movq	<rip>, %rdi # <addr>
               	movabsq	$-0x12a05f200, %r11     # imm = 0xFFFFFFFED5FA0E00
               	cmpq	%r11, %rdi
               	jne	<addr>
               	movabsq	$-0x12a05f200, %r11     # imm = 0xFFFFFFFED5FA0E00
               	cmpq	%r11, %rax
               	jne	<addr>
               	leaq	<rip>, %rdi # <addr>
               	movq	%rcx, <rip> # <addr>
               	movq	%rcx, <rip> # <addr>
               	movq	%rcx, %rax
               	lock
               	cmpxchgq	%rsi, (%rdi)
               	cmpq	%rcx, %rax
               	jne	<addr>
               	cmpq	$0x9, <rip> # <addr>
               	jne	<addr>
               	movq	<rip>, %rax # <addr>
               	movabsq	$-0x12a05f200, %r11     # imm = 0xFFFFFFFED5FA0E00
               	cmpq	%r11, %rax
               	je	<addr>
               	movl	$0x8f, %eax
               	retq
               	leaq	<rip>, %rdi # <addr>
               	movq	%rcx, <rip> # <addr>
               	movq	%rdx, <rip> # <addr>
               	movq	%rdx, %rax
               	lock
               	cmpxchgq	%rsi, (%rdi)
               	cmpq	%rdx, %rax
               	sete	%dil
               	movzbq	%dil, %rdi
               	testq	%rdi, %rdi
               	je	<addr>
               	testl	%edi, %edi
               	jne	<addr>
               	movq	<rip>, %rax # <addr>
               	movabsq	$-0x12a05f200, %r11     # imm = 0xFFFFFFFED5FA0E00
               	cmpq	%r11, %rax
               	jne	<addr>
               	movq	<rip>, %rax # <addr>
               	movabsq	$-0x12a05f200, %r11     # imm = 0xFFFFFFFED5FA0E00
               	cmpq	%r11, %rax
               	je	<addr>
               	movl	$0x8f, %eax
               	retq
               	leaq	<rip>, %rax # <addr>
               	movq	%rcx, (%rax)
               	movq	(%rax), %rdi
               	movabsq	$-0x12a05f200, %r11     # imm = 0xFFFFFFFED5FA0E00
               	cmpq	%r11, %rdi
               	je	<addr>
               	movl	$0x8f, %eax
               	retq
               	movq	%rdx, (%rax)
               	movq	(%rax), %rdx
               	movabsq	$-0x12a05f1ff, %r11     # imm = 0xFFFFFFFED5FA0E01
               	cmpq	%r11, %rdx
               	je	<addr>
               	movl	$0x8f, %eax
               	retq
               	movq	(%rax), %rdx
               	movabsq	$-0x12a05f1ff, %r11     # imm = 0xFFFFFFFED5FA0E01
               	cmpq	%r11, %rdx
               	je	<addr>
               	movl	$0x8f, %eax
               	retq
               	movq	%rcx, %r10
               	xchgq	%r10, (%rax)
               	movq	(%rax), %rdx
               	movabsq	$-0x12a05f200, %r11     # imm = 0xFFFFFFFED5FA0E00
               	cmpq	%r11, %rdx
               	je	<addr>
               	movl	$0x8f, %eax
               	retq
               	movl	$0x3, %edx
               	movq	%rdx, %rdi
               	lock
               	xaddq	%rdi, (%rax)
               	movabsq	$-0x12a05f200, %r11     # imm = 0xFFFFFFFED5FA0E00
               	movq	%rdi, %rax
               	cmpq	%r11, %rdi
               	jne	<addr>
               	movq	<rip>, %rax # <addr>
               	movabsq	$-0x12a05f1fd, %r11     # imm = 0xFFFFFFFED5FA0E03
               	cmpq	%r11, %rax
               	je	<addr>
               	movl	$0x8f, %eax
               	retq
               	leaq	<rip>, %rax # <addr>
               	negq	%rdx
               	lock
               	xaddq	%rdx, (%rax)
               	leaq	-0x3(%rdx), %rax
               	movabsq	$-0x12a05f200, %r11     # imm = 0xFFFFFFFED5FA0E00
               	cmpq	%r11, %rax
               	jne	<addr>
               	movq	<rip>, %rax # <addr>
               	movabsq	$-0x12a05f200, %r11     # imm = 0xFFFFFFFED5FA0E00
               	cmpq	%r11, %rax
               	je	<addr>
               	movl	$0x8f, %eax
               	retq
               	leaq	<rip>, %rdx # <addr>
               	movl	$0x6, %edi
               	movq	(%rdx), %rax
               	movq	%rax, %r10
               	xorq	%rdi, %r10
               	lock
               	cmpxchgq	%r10, (%rdx)
               	jne	<addr>
               	movabsq	$-0x12a05f200, %r11     # imm = 0xFFFFFFFED5FA0E00
               	cmpq	%r11, %rax
               	jne	<addr>
               	movq	<rip>, %rax # <addr>
               	movabsq	$-0x12a05f1fa, %r11     # imm = 0xFFFFFFFED5FA0E06
               	cmpq	%r11, %rax
               	je	<addr>
               	movl	$0x8f, %eax
               	retq
               	leaq	<rip>, %rdx # <addr>
               	movq	%rcx, <rip> # <addr>
               	movq	%rcx, %rax
               	lock
               	cmpxchgq	%rsi, (%rdx)
               	movabsq	$-0x12a05f200, %r11     # imm = 0xFFFFFFFED5FA0E00
               	cmpq	%r11, %rax
               	jne	<addr>
               	cmpq	$0x9, <rip> # <addr>
               	je	<addr>
               	movl	$0x8f, %eax
               	retq
               	leaq	<rip>, %rdi # <addr>
               	movl	$0x8, %edx
               	movq	%rcx, %rax
               	lock
               	cmpxchgq	%rdx, (%rdi)
               	cmpq	$0x9, %rax
               	jne	<addr>
               	cmpq	$0x9, <rip> # <addr>
               	je	<addr>
               	movl	$0x8f, %eax
               	retq
               	leaq	<rip>, %rdi # <addr>
               	movq	%rsi, %rax
               	lock
               	cmpxchgq	%rcx, (%rdi)
               	cmpq	$0x9, %rax
               	jne	<addr>
               	movq	<rip>, %rax # <addr>
               	movabsq	$-0x12a05f200, %r11     # imm = 0xFFFFFFFED5FA0E00
               	cmpq	%r11, %rax
               	je	<addr>
               	movl	$0x8f, %eax
               	retq
               	leaq	<rip>, %rcx # <addr>
               	movq	%rsi, %rax
               	lock
               	cmpxchgq	%rdx, (%rcx)
               	cmpq	$0x9, %rax
               	je	<addr>
               	movq	<rip>, %rax # <addr>
               	movabsq	$-0x12a05f200, %r11     # imm = 0xFFFFFFFED5FA0E00
               	cmpq	%r11, %rax
               	je	<addr>
               	movl	$0x8f, %eax
               	retq
               	leaq	<rip>, %rax # <addr>
               	movl	$0x7, %ecx
               	xchgq	%rcx, (%rax)
               	movabsq	$-0x12a05f200, %r11     # imm = 0xFFFFFFFED5FA0E00
               	movq	%rcx, %rax
               	cmpq	%r11, %rcx
               	jne	<addr>
               	cmpq	$0x7, <rip> # <addr>
               	je	<addr>
               	movl	$0x8f, %eax
               	retq
               	leaq	<rip>, %rcx # <addr>
               	xorl	%eax, %eax
               	movq	%rax, (%rcx)
               	cmpq	$0x0, <rip> # <addr>
               	je	<addr>
               	movl	$0x8f, %eax
               	retq
               	retq
               	movq	%rax, <rip> # <addr>
               	jmp	<addr>
               	movq	%rax, <rip> # <addr>
               	jmp	<addr>
               	movl	$0x8f, %eax
               	retq
               	movq	%rax, <rip> # <addr>
               	jmp	<addr>
               	movq	%rax, <rip> # <addr>
               	jmp	<addr>
               	movl	$0x8f, %eax
               	retq
               	movq	%rax, <rip> # <addr>
               	jmp	<addr>
               	movq	%rax, <rip> # <addr>
               	jmp	<addr>
               	movl	$0x8f, %eax
               	retq
               	movq	%rax, <rip> # <addr>
               	jmp	<addr>
               	movq	%rax, <rip> # <addr>
               	jmp	<addr>
               	movl	$0x8f, %eax
               	retq
               	movq	%rax, <rip> # <addr>
               	jmp	<addr>
               	movq	%rax, <rip> # <addr>
               	jmp	<addr>
               	movl	$0x8f, %eax
               	retq
               	movq	%rax, <rip> # <addr>
               	jmp	<addr>
               	movq	%rax, <rip> # <addr>
               	jmp	<addr>
               	movl	$0x8f, %eax
               	retq
               	movq	%rax, <rip> # <addr>
               	jmp	<addr>
               	movq	%rax, <rip> # <addr>
               	jmp	<addr>
               	movl	$0x8f, %eax
               	retq

<main>:
               	subq	$0x18, %rsp
               	leaq	<rip>, %rsi # <addr>
               	movq	$-0x3, %rdi
               	movb	%dil, <rip> # <addr>
               	movl	$0x3, %edx
               	movq	%rdx, %rax
               	lock
               	xaddb	%al, (%rsi)
               	movsbq	%al, %rax
               	cmpl	$-0x3, %eax
               	jne	<addr>
               	cmpb	$0x0, <rip> # <addr>
               	je	<addr>
               	movl	$0x90, %eax
               	addq	$0x18, %rsp
               	retq
               	movb	%dil, <rip> # <addr>
               	movq	%rdx, %rax
               	negq	%rax
               	lock
               	xaddb	%al, (%rsi)
               	movsbq	%al, %rax
               	cmpl	$-0x3, %eax
               	jne	<addr>
               	cmpb	$-0x6, <rip> # <addr>
               	jne	<addr>
               	movb	%dil, <rip> # <addr>
               	movl	$0x6, %r8d
               	movzbq	(%rsi), %rax
               	movq	%rax, %r10
               	andq	%r8, %r10
               	lock
               	cmpxchgb	%r10b, (%rsi)
               	jne	<addr>
               	movsbq	%al, %rax
               	cmpl	$-0x3, %eax
               	jne	<addr>
               	cmpb	$0x4, <rip> # <addr>
               	jne	<addr>
               	movb	%dil, <rip> # <addr>
               	movzbq	(%rsi), %rax
               	movq	%rax, %r10
               	orq	%r8, %r10
               	lock
               	cmpxchgb	%r10b, (%rsi)
               	jne	<addr>
               	movsbq	%al, %rax
               	cmpl	$-0x3, %eax
               	jne	<addr>
               	cmpb	$-0x1, <rip> # <addr>
               	jne	<addr>
               	movb	%dil, <rip> # <addr>
               	movzbq	(%rsi), %rax
               	movq	%rax, %r10
               	xorq	%r8, %r10
               	lock
               	cmpxchgb	%r10b, (%rsi)
               	jne	<addr>
               	movsbq	%al, %rax
               	cmpl	$-0x3, %eax
               	jne	<addr>
               	cmpb	$-0x5, <rip> # <addr>
               	jne	<addr>
               	movb	%dil, <rip> # <addr>
               	movl	$0x9, %ecx
               	movq	%rcx, %rax
               	xchgb	%al, (%rsi)
               	movsbq	%al, %rax
               	cmpl	$-0x3, %eax
               	jne	<addr>
               	cmpb	$0x9, <rip> # <addr>
               	jne	<addr>
               	movb	%dil, <rip> # <addr>
               	movq	%rdx, %rax
               	lock
               	xaddb	%al, (%rsi)
               	movsbq	%al, %rax
               	addl	$0x3, %eax
               	movsbq	%al, %rax
               	testl	%eax, %eax
               	jne	<addr>
               	cmpb	$0x0, <rip> # <addr>
               	jne	<addr>
               	movb	%dil, <rip> # <addr>
               	movq	%rdx, %rax
               	negq	%rax
               	lock
               	xaddb	%al, (%rsi)
               	movsbq	%al, %rax
               	subl	$0x3, %eax
               	movsbq	%al, %rax
               	cmpl	$-0x6, %eax
               	jne	<addr>
               	cmpb	$-0x6, <rip> # <addr>
               	jne	<addr>
               	movb	%dil, <rip> # <addr>
               	movzbq	(%rsi), %rax
               	movq	%rax, %r10
               	andq	%r8, %r10
               	lock
               	cmpxchgb	%r10b, (%rsi)
               	jne	<addr>
               	movsbq	%al, %rax
               	andl	%r8d, %eax
               	cmpl	$0x4, %eax
               	jne	<addr>
               	cmpb	$0x4, <rip> # <addr>
               	jne	<addr>
               	movb	%dil, <rip> # <addr>
               	movzbq	(%rsi), %rax
               	movq	%rax, %r10
               	orq	%r8, %r10
               	lock
               	cmpxchgb	%r10b, (%rsi)
               	jne	<addr>
               	movsbq	%al, %rax
               	orl	%r8d, %eax
               	cmpl	$-0x1, %eax
               	jne	<addr>
               	cmpb	$-0x1, <rip> # <addr>
               	jne	<addr>
               	movb	%dil, <rip> # <addr>
               	movzbq	(%rsi), %rax
               	movq	%rax, %r10
               	xorq	%r8, %r10
               	lock
               	cmpxchgb	%r10b, (%rsi)
               	jne	<addr>
               	movsbq	%al, %rax
               	xorl	%r8d, %eax
               	cmpl	$-0x5, %eax
               	jne	<addr>
               	cmpb	$-0x5, <rip> # <addr>
               	jne	<addr>
               	movb	%dil, <rip> # <addr>
               	lock
               	addb	%dl, (%rsi)
               	lock
               	subb	$0x1, (%rsi)
               	cmpb	$-0x1, <rip> # <addr>
               	jne	<addr>
               	movb	%dil, <rip> # <addr>
               	lock
               	andb	$0xe, (%rsi)
               	lock
               	orb	$0x1, (%rsi)
               	lock
               	xorb	%dl, (%rsi)
               	cmpb	$0xe, <rip> # <addr>
               	jne	<addr>
               	movb	%dil, <rip> # <addr>
               	movl	$0x5, %eax
               	movq	%rax, %r10
               	xchgb	%r10b, (%rsi)
               	cmpb	$0x5, <rip> # <addr>
               	jne	<addr>
               	movb	%dil, <rip> # <addr>
               	movzbq	%dil, %rax
               	lock
               	cmpxchgb	%cl, (%rsi)
               	cmpl	$0xfd, %eax
               	jne	<addr>
               	cmpb	$0x9, <rip> # <addr>
               	jne	<addr>
               	movb	%dil, <rip> # <addr>
               	movq	$-0x2, %r8
               	movzbq	%r8b, %rax
               	lock
               	cmpxchgb	%cl, (%rsi)
               	cmpl	$0xfe, %eax
               	je	<addr>
               	cmpb	$-0x3, <rip> # <addr>
               	jne	<addr>
               	movsbq	%al, %rax
               	cmpl	$-0x3, %eax
               	jne	<addr>
               	movb	%dil, <rip> # <addr>
               	movzbq	%r8b, %rax
               	lock
               	cmpxchgb	%cl, (%rsi)
               	cmpl	$0xfe, %eax
               	je	<addr>
               	cmpb	$-0x3, <rip> # <addr>
               	jne	<addr>
               	movsbq	%al, %rax
               	cmpl	$-0x3, %eax
               	jne	<addr>
               	movb	%dil, <rip> # <addr>
               	movb	%dil, <rip> # <addr>
               	movzbq	%dil, %rax
               	lock
               	cmpxchgb	%cl, (%rsi)
               	cmpl	$0xfd, %eax
               	jne	<addr>
               	cmpb	$0x9, <rip> # <addr>
               	jne	<addr>
               	cmpb	$-0x3, <rip> # <addr>
               	jne	<addr>
               	movb	%dil, <rip> # <addr>
               	movb	%r8b, <rip> # <addr>
               	movzbq	%r8b, %rax
               	lock
               	cmpxchgb	%cl, (%rsi)
               	cmpl	$0xfe, %eax
               	je	<addr>
               	movb	%al, <rip> # <addr>
               	cmpb	$-0x3, <rip> # <addr>
               	jne	<addr>
               	movsbq	%al, %rax
               	cmpl	$-0x3, %eax
               	jne	<addr>
               	movb	%dil, (%rsi)
               	movzbq	(%rsi), %rax
               	movsbq	%al, %rax
               	cmpl	$-0x3, %eax
               	jne	<addr>
               	movb	%r8b, (%rsi)
               	movzbq	(%rsi), %rax
               	movsbq	%al, %rax
               	cmpl	$-0x2, %eax
               	jne	<addr>
               	movzbq	(%rsi), %rax
               	movsbq	%al, %rax
               	cmpl	$-0x2, %eax
               	jne	<addr>
               	movq	%rdi, %r10
               	xchgb	%r10b, (%rsi)
               	movzbq	(%rsi), %rax
               	movsbq	%al, %rax
               	cmpl	$-0x3, %eax
               	jne	<addr>
               	movq	%rdx, %rax
               	lock
               	xaddb	%al, (%rsi)
               	movsbq	%al, %rax
               	cmpl	$-0x3, %eax
               	jne	<addr>
               	cmpb	$0x0, <rip> # <addr>
               	jne	<addr>
               	movq	%rdx, %rax
               	negq	%rax
               	lock
               	xaddb	%al, (%rsi)
               	movsbq	%al, %rax
               	subl	$0x3, %eax
               	movsbq	%al, %rax
               	cmpl	$-0x3, %eax
               	jne	<addr>
               	cmpb	$-0x3, <rip> # <addr>
               	jne	<addr>
               	movl	$0x6, %r8d
               	movzbq	(%rsi), %rax
               	movq	%rax, %r10
               	xorq	%r8, %r10
               	lock
               	cmpxchgb	%r10b, (%rsi)
               	jne	<addr>
               	movsbq	%al, %rax
               	cmpl	$-0x3, %eax
               	jne	<addr>
               	cmpb	$-0x5, <rip> # <addr>
               	jne	<addr>
               	movb	%dil, <rip> # <addr>
               	movzbq	%dil, %rax
               	lock
               	cmpxchgb	%cl, (%rsi)
               	movsbq	%al, %rax
               	cmpl	$-0x3, %eax
               	jne	<addr>
               	cmpb	$0x9, <rip> # <addr>
               	jne	<addr>
               	movl	$0x8, %r9d
               	movzbq	%dil, %rax
               	lock
               	cmpxchgb	%r9b, (%rsi)
               	movsbq	%al, %rax
               	cmpl	$0x9, %eax
               	jne	<addr>
               	cmpb	$0x9, <rip> # <addr>
               	jne	<addr>
               	movzbq	%cl, %rax
               	lock
               	cmpxchgb	%dil, (%rsi)
               	cmpl	$0x9, %eax
               	jne	<addr>
               	cmpb	$-0x3, <rip> # <addr>
               	jne	<addr>
               	movzbq	%cl, %rax
               	lock
               	cmpxchgb	%r9b, (%rsi)
               	cmpl	$0x9, %eax
               	je	<addr>
               	cmpb	$-0x3, <rip> # <addr>
               	jne	<addr>
               	movl	$0x7, %eax
               	xchgb	%al, (%rsi)
               	movsbq	%al, %rax
               	cmpl	$-0x3, %eax
               	jne	<addr>
               	cmpb	$0x7, <rip> # <addr>
               	jne	<addr>
               	xorl	%eax, %eax
               	movb	%al, (%rsi)
               	cmpb	$0x0, <rip> # <addr>
               	jne	<addr>
               	leaq	<rip>, %rsi # <addr>
               	movl	$0xfa, %edi
               	movb	%dil, <rip> # <addr>
               	movq	%rdx, %rax
               	lock
               	xaddb	%al, (%rsi)
               	andl	$0xff, %eax
               	cmpl	$0xfa, %eax
               	jne	<addr>
               	cmpb	$-0x3, <rip> # <addr>
               	je	<addr>
               	movl	$0x91, %eax
               	jmp	<addr>
               	movb	%dil, <rip> # <addr>
               	movq	%rdx, %rax
               	negq	%rax
               	lock
               	xaddb	%al, (%rsi)
               	andl	$0xff, %eax
               	cmpl	$0xfa, %eax
               	jne	<addr>
               	cmpb	$-0x9, <rip> # <addr>
               	jne	<addr>
               	movb	%dil, <rip> # <addr>
               	movzbq	(%rsi), %rax
               	movq	%rax, %r10
               	andq	%r8, %r10
               	lock
               	cmpxchgb	%r10b, (%rsi)
               	jne	<addr>
               	andl	$0xff, %eax
               	cmpl	$0xfa, %eax
               	jne	<addr>
               	cmpb	$0x2, <rip> # <addr>
               	jne	<addr>
               	movb	%dil, <rip> # <addr>
               	movzbq	(%rsi), %rax
               	movq	%rax, %r10
               	orq	%r8, %r10
               	lock
               	cmpxchgb	%r10b, (%rsi)
               	jne	<addr>
               	andl	$0xff, %eax
               	cmpl	$0xfa, %eax
               	jne	<addr>
               	cmpb	$-0x2, <rip> # <addr>
               	jne	<addr>
               	movb	%dil, <rip> # <addr>
               	movzbq	(%rsi), %rax
               	movq	%rax, %r10
               	xorq	%r8, %r10
               	lock
               	cmpxchgb	%r10b, (%rsi)
               	jne	<addr>
               	andl	$0xff, %eax
               	cmpl	$0xfa, %eax
               	jne	<addr>
               	cmpb	$-0x4, <rip> # <addr>
               	jne	<addr>
               	movb	%dil, <rip> # <addr>
               	movq	%rcx, %rax
               	xchgb	%al, (%rsi)
               	andl	$0xff, %eax
               	cmpl	$0xfa, %eax
               	jne	<addr>
               	cmpb	$0x9, <rip> # <addr>
               	jne	<addr>
               	movb	%dil, <rip> # <addr>
               	movq	%rdx, %rax
               	lock
               	xaddb	%al, (%rsi)
               	andl	$0xff, %eax
               	addl	$0x3, %eax
               	andl	$0xff, %eax
               	cmpl	$0xfd, %eax
               	jne	<addr>
               	cmpb	$-0x3, <rip> # <addr>
               	jne	<addr>
               	movb	%dil, <rip> # <addr>
               	movq	%rdx, %rax
               	negq	%rax
               	lock
               	xaddb	%al, (%rsi)
               	andl	$0xff, %eax
               	subl	$0x3, %eax
               	andl	$0xff, %eax
               	cmpl	$0xf7, %eax
               	jne	<addr>
               	cmpb	$-0x9, <rip> # <addr>
               	jne	<addr>
               	movb	%dil, <rip> # <addr>
               	movzbq	(%rsi), %rax
               	movq	%rax, %r10
               	andq	%r8, %r10
               	lock
               	cmpxchgb	%r10b, (%rsi)
               	jne	<addr>
               	andl	$0xff, %eax
               	andl	%r8d, %eax
               	cmpl	$0x2, %eax
               	jne	<addr>
               	cmpb	$0x2, <rip> # <addr>
               	jne	<addr>
               	movb	%dil, <rip> # <addr>
               	movzbq	(%rsi), %rax
               	movq	%rax, %r10
               	orq	%r8, %r10
               	lock
               	cmpxchgb	%r10b, (%rsi)
               	jne	<addr>
               	andl	$0xff, %eax
               	orl	%r8d, %eax
               	cmpl	$0xfe, %eax
               	jne	<addr>
               	cmpb	$-0x2, <rip> # <addr>
               	jne	<addr>
               	movb	%dil, <rip> # <addr>
               	movzbq	(%rsi), %rax
               	movq	%rax, %r10
               	xorq	%r8, %r10
               	lock
               	cmpxchgb	%r10b, (%rsi)
               	jne	<addr>
               	andl	$0xff, %eax
               	xorl	%r8d, %eax
               	cmpl	$0xfc, %eax
               	jne	<addr>
               	cmpb	$-0x4, <rip> # <addr>
               	jne	<addr>
               	movb	%dil, <rip> # <addr>
               	lock
               	addb	%dl, (%rsi)
               	lock
               	subb	$0x1, (%rsi)
               	cmpb	$-0x4, <rip> # <addr>
               	jne	<addr>
               	movb	%dil, <rip> # <addr>
               	lock
               	andb	$0xe, (%rsi)
               	lock
               	orb	$0x1, (%rsi)
               	lock
               	xorb	%dl, (%rsi)
               	cmpb	$0x8, <rip> # <addr>
               	jne	<addr>
               	movb	%dil, <rip> # <addr>
               	movl	$0x5, %eax
               	movq	%rax, %r10
               	xchgb	%r10b, (%rsi)
               	cmpb	$0x5, <rip> # <addr>
               	jne	<addr>
               	movb	%dil, <rip> # <addr>
               	movzbq	%dil, %rax
               	lock
               	cmpxchgb	%cl, (%rsi)
               	cmpl	$0xfa, %eax
               	jne	<addr>
               	cmpb	$0x9, <rip> # <addr>
               	jne	<addr>
               	movb	%dil, <rip> # <addr>
               	movl	$0xfb, %r8d
               	movzbq	%r8b, %rax
               	lock
               	cmpxchgb	%cl, (%rsi)
               	cmpl	$0xfb, %eax
               	je	<addr>
               	cmpb	$-0x6, <rip> # <addr>
               	jne	<addr>
               	cmpl	$0xfa, %eax
               	jne	<addr>
               	movb	%dil, <rip> # <addr>
               	movzbq	%r8b, %rax
               	lock
               	cmpxchgb	%cl, (%rsi)
               	cmpl	$0xfb, %eax
               	je	<addr>
               	cmpb	$-0x6, <rip> # <addr>
               	jne	<addr>
               	cmpl	$0xfa, %eax
               	jne	<addr>
               	movb	%dil, <rip> # <addr>
               	movb	%dil, <rip> # <addr>
               	movzbq	%dil, %rax
               	lock
               	cmpxchgb	%cl, (%rsi)
               	cmpl	$0xfa, %eax
               	jne	<addr>
               	cmpb	$0x9, <rip> # <addr>
               	jne	<addr>
               	cmpb	$-0x6, <rip> # <addr>
               	jne	<addr>
               	movb	%dil, <rip> # <addr>
               	movb	%r8b, <rip> # <addr>
               	movzbq	%r8b, %rax
               	lock
               	cmpxchgb	%cl, (%rsi)
               	cmpl	$0xfb, %eax
               	je	<addr>
               	movb	%al, <rip> # <addr>
               	cmpb	$-0x6, <rip> # <addr>
               	jne	<addr>
               	cmpl	$0xfa, %eax
               	jne	<addr>
               	movb	%dil, (%rsi)
               	movzbq	(%rsi), %rax
               	cmpl	$0xfa, %eax
               	jne	<addr>
               	movb	%r8b, (%rsi)
               	movzbq	(%rsi), %rax
               	cmpl	$0xfb, %eax
               	jne	<addr>
               	movzbq	(%rsi), %rax
               	cmpl	$0xfb, %eax
               	jne	<addr>
               	movq	%rdi, %r10
               	xchgb	%r10b, (%rsi)
               	movzbq	(%rsi), %rax
               	cmpl	$0xfa, %eax
               	jne	<addr>
               	movq	%rdx, %rax
               	lock
               	xaddb	%al, (%rsi)
               	andl	$0xff, %eax
               	cmpl	$0xfa, %eax
               	jne	<addr>
               	cmpb	$-0x3, <rip> # <addr>
               	jne	<addr>
               	movq	%rdx, %rax
               	negq	%rax
               	lock
               	xaddb	%al, (%rsi)
               	andl	$0xff, %eax
               	subl	$0x3, %eax
               	andl	$0xff, %eax
               	cmpl	$0xfa, %eax
               	jne	<addr>
               	cmpb	$-0x6, <rip> # <addr>
               	jne	<addr>
               	movl	$0x6, %r8d
               	movzbq	(%rsi), %rax
               	movq	%rax, %r10
               	xorq	%r8, %r10
               	lock
               	cmpxchgb	%r10b, (%rsi)
               	jne	<addr>
               	andl	$0xff, %eax
               	cmpl	$0xfa, %eax
               	jne	<addr>
               	cmpb	$-0x4, <rip> # <addr>
               	jne	<addr>
               	movb	%dil, <rip> # <addr>
               	movzbq	%dil, %rax
               	lock
               	cmpxchgb	%cl, (%rsi)
               	cmpl	$0xfa, %eax
               	jne	<addr>
               	cmpb	$0x9, <rip> # <addr>
               	jne	<addr>
               	movl	$0x8, %r9d
               	movzbq	%dil, %rax
               	lock
               	cmpxchgb	%r9b, (%rsi)
               	cmpl	$0x9, %eax
               	jne	<addr>
               	cmpb	$0x9, <rip> # <addr>
               	jne	<addr>
               	movzbq	%cl, %rax
               	lock
               	cmpxchgb	%dil, (%rsi)
               	cmpl	$0x9, %eax
               	jne	<addr>
               	cmpb	$-0x6, <rip> # <addr>
               	jne	<addr>
               	movzbq	%cl, %rax
               	lock
               	cmpxchgb	%r9b, (%rsi)
               	cmpl	$0x9, %eax
               	je	<addr>
               	cmpb	$-0x6, <rip> # <addr>
               	jne	<addr>
               	movl	$0x7, %eax
               	xchgb	%al, (%rsi)
               	andl	$0xff, %eax
               	cmpl	$0xfa, %eax
               	jne	<addr>
               	cmpb	$0x7, <rip> # <addr>
               	jne	<addr>
               	xorl	%eax, %eax
               	movb	%al, (%rsi)
               	cmpb	$0x0, <rip> # <addr>
               	jne	<addr>
               	leaq	<rip>, %rsi # <addr>
               	movq	$-0x12c, %rdi           # imm = 0xFED4
               	movw	%di, <rip> # <addr>
               	movq	%rdx, %rax
               	lock		xaddw	%ax, (%rsi)
               	movswq	%ax, %rax
               	cmpl	$0xfffffed4, %eax       # imm = 0xFFFFFED4
               	jne	<addr>
               	cmpw	$0xfed7, <rip> # imm = 0xFED7
                                                # <addr>
               	je	<addr>
               	movl	$0x92, %eax
               	jmp	<addr>
               	movw	%di, <rip> # <addr>
               	movq	%rdx, %rax
               	negq	%rax
               	lock		xaddw	%ax, (%rsi)
               	movswq	%ax, %rax
               	cmpl	$0xfffffed4, %eax       # imm = 0xFFFFFED4
               	jne	<addr>
               	cmpw	$0xfed1, <rip> # imm = 0xFED1
                                                # <addr>
               	jne	<addr>
               	movw	%di, <rip> # <addr>
               	movzwq	(%rsi), %rax
               	movq	%rax, %r10
               	andq	%r8, %r10
               	lock		cmpxchgw	%r10w, (%rsi)
               	jne	<addr>
               	movswq	%ax, %rax
               	cmpl	$0xfffffed4, %eax       # imm = 0xFFFFFED4
               	jne	<addr>
               	cmpw	$0x4, <rip> # <addr>
               	jne	<addr>
               	movw	%di, <rip> # <addr>
               	movzwq	(%rsi), %rax
               	movq	%rax, %r10
               	orq	%r8, %r10
               	lock		cmpxchgw	%r10w, (%rsi)
               	jne	<addr>
               	movswq	%ax, %rax
               	cmpl	$0xfffffed4, %eax       # imm = 0xFFFFFED4
               	jne	<addr>
               	cmpw	$0xfed6, <rip> # imm = 0xFED6
                                                # <addr>
               	jne	<addr>
               	movw	%di, <rip> # <addr>
               	movzwq	(%rsi), %rax
               	movq	%rax, %r10
               	xorq	%r8, %r10
               	lock		cmpxchgw	%r10w, (%rsi)
               	jne	<addr>
               	movswq	%ax, %rax
               	cmpl	$0xfffffed4, %eax       # imm = 0xFFFFFED4
               	jne	<addr>
               	cmpw	$0xfed2, <rip> # imm = 0xFED2
                                                # <addr>
               	jne	<addr>
               	movw	%di, <rip> # <addr>
               	movq	%rcx, %rax
               	xchgw	%ax, (%rsi)
               	movswq	%ax, %rax
               	cmpl	$0xfffffed4, %eax       # imm = 0xFFFFFED4
               	jne	<addr>
               	cmpw	$0x9, <rip> # <addr>
               	jne	<addr>
               	movw	%di, <rip> # <addr>
               	movq	%rdx, %rax
               	lock		xaddw	%ax, (%rsi)
               	movswq	%ax, %rax
               	addl	$0x3, %eax
               	movswq	%ax, %rax
               	cmpl	$0xfffffed7, %eax       # imm = 0xFFFFFED7
               	jne	<addr>
               	cmpw	$0xfed7, <rip> # imm = 0xFED7
                                                # <addr>
               	jne	<addr>
               	movw	%di, <rip> # <addr>
               	movq	%rdx, %rax
               	negq	%rax
               	lock		xaddw	%ax, (%rsi)
               	movswq	%ax, %rax
               	subl	$0x3, %eax
               	movswq	%ax, %rax
               	cmpl	$0xfffffed1, %eax       # imm = 0xFFFFFED1
               	jne	<addr>
               	cmpw	$0xfed1, <rip> # imm = 0xFED1
                                                # <addr>
               	jne	<addr>
               	movw	%di, <rip> # <addr>
               	movzwq	(%rsi), %rax
               	movq	%rax, %r10
               	andq	%r8, %r10
               	lock		cmpxchgw	%r10w, (%rsi)
               	jne	<addr>
               	movswq	%ax, %rax
               	andl	%r8d, %eax
               	cmpl	$0x4, %eax
               	jne	<addr>
               	cmpw	$0x4, <rip> # <addr>
               	jne	<addr>
               	movw	%di, <rip> # <addr>
               	movzwq	(%rsi), %rax
               	movq	%rax, %r10
               	orq	%r8, %r10
               	lock		cmpxchgw	%r10w, (%rsi)
               	jne	<addr>
               	movswq	%ax, %rax
               	orl	%r8d, %eax
               	cmpl	$0xfffffed6, %eax       # imm = 0xFFFFFED6
               	jne	<addr>
               	cmpw	$0xfed6, <rip> # imm = 0xFED6
                                                # <addr>
               	jne	<addr>
               	movw	%di, <rip> # <addr>
               	movzwq	(%rsi), %rax
               	movq	%rax, %r10
               	xorq	%r8, %r10
               	lock		cmpxchgw	%r10w, (%rsi)
               	jne	<addr>
               	movswq	%ax, %rax
               	xorl	%r8d, %eax
               	cmpl	$0xfffffed2, %eax       # imm = 0xFFFFFED2
               	jne	<addr>
               	cmpw	$0xfed2, <rip> # imm = 0xFED2
                                                # <addr>
               	jne	<addr>
               	movw	%di, <rip> # <addr>
               	lock		addw	%dx, (%rsi)
               	lock		subw	$0x1, (%rsi)
               	cmpw	$0xfed6, <rip> # imm = 0xFED6
                                                # <addr>
               	jne	<addr>
               	movw	%di, <rip> # <addr>
               	lock		andw	$0xe, (%rsi)
               	lock		orw	$0x1, (%rsi)
               	lock		xorw	%dx, (%rsi)
               	cmpw	$0x6, <rip> # <addr>
               	jne	<addr>
               	movw	%di, <rip> # <addr>
               	movl	$0x5, %eax
               	movq	%rax, %r10
               	xchgw	%r10w, (%rsi)
               	cmpw	$0x5, <rip> # <addr>
               	jne	<addr>
               	movw	%di, <rip> # <addr>
               	movzwl	%di, %eax
               	lock		cmpxchgw	%cx, (%rsi)
               	cmpl	$0xfed4, %eax           # imm = 0xFED4
               	jne	<addr>
               	cmpw	$0x9, <rip> # <addr>
               	jne	<addr>
               	movw	%di, <rip> # <addr>
               	movq	$-0x12b, %r8            # imm = 0xFED5
               	movzwl	%r8w, %eax
               	lock		cmpxchgw	%cx, (%rsi)
               	cmpl	$0xfed5, %eax           # imm = 0xFED5
               	je	<addr>
               	cmpw	$0xfed4, <rip> # imm = 0xFED4
                                                # <addr>
               	jne	<addr>
               	movswq	%ax, %rax
               	cmpl	$0xfffffed4, %eax       # imm = 0xFFFFFED4
               	jne	<addr>
               	movw	%di, <rip> # <addr>
               	movzwl	%r8w, %eax
               	lock		cmpxchgw	%cx, (%rsi)
               	cmpl	$0xfed5, %eax           # imm = 0xFED5
               	je	<addr>
               	cmpw	$0xfed4, <rip> # imm = 0xFED4
                                                # <addr>
               	jne	<addr>
               	movswq	%ax, %rax
               	cmpl	$0xfffffed4, %eax       # imm = 0xFFFFFED4
               	jne	<addr>
               	movw	%di, <rip> # <addr>
               	movw	%di, <rip> # <addr>
               	movzwl	%di, %eax
               	lock		cmpxchgw	%cx, (%rsi)
               	cmpl	$0xfed4, %eax           # imm = 0xFED4
               	jne	<addr>
               	cmpw	$0x9, <rip> # <addr>
               	jne	<addr>
               	cmpw	$0xfed4, <rip> # imm = 0xFED4
                                                # <addr>
               	jne	<addr>
               	movw	%di, <rip> # <addr>
               	movw	%r8w, <rip> # <addr>
               	movzwl	%r8w, %eax
               	lock		cmpxchgw	%cx, (%rsi)
               	cmpl	$0xfed5, %eax           # imm = 0xFED5
               	je	<addr>
               	movw	%ax, <rip> # <addr>
               	cmpw	$0xfed4, <rip> # imm = 0xFED4
                                                # <addr>
               	jne	<addr>
               	movswq	%ax, %rax
               	cmpl	$0xfffffed4, %eax       # imm = 0xFFFFFED4
               	jne	<addr>
               	movw	%di, (%rsi)
               	movzwq	(%rsi), %rax
               	movswq	%ax, %rax
               	cmpl	$0xfffffed4, %eax       # imm = 0xFFFFFED4
               	jne	<addr>
               	movw	%r8w, (%rsi)
               	movzwq	(%rsi), %rax
               	movswq	%ax, %rax
               	cmpl	$0xfffffed5, %eax       # imm = 0xFFFFFED5
               	jne	<addr>
               	movzwq	(%rsi), %rax
               	movswq	%ax, %rax
               	cmpl	$0xfffffed5, %eax       # imm = 0xFFFFFED5
               	jne	<addr>
               	movq	%rdi, %r10
               	xchgw	%r10w, (%rsi)
               	movzwq	(%rsi), %rax
               	movswq	%ax, %rax
               	cmpl	$0xfffffed4, %eax       # imm = 0xFFFFFED4
               	jne	<addr>
               	movq	%rdx, %rax
               	lock		xaddw	%ax, (%rsi)
               	movswq	%ax, %rax
               	cmpl	$0xfffffed4, %eax       # imm = 0xFFFFFED4
               	jne	<addr>
               	cmpw	$0xfed7, <rip> # imm = 0xFED7
                                                # <addr>
               	jne	<addr>
               	movq	%rdx, %rax
               	negq	%rax
               	lock		xaddw	%ax, (%rsi)
               	movswq	%ax, %rax
               	subl	$0x3, %eax
               	movswq	%ax, %rax
               	cmpl	$0xfffffed4, %eax       # imm = 0xFFFFFED4
               	jne	<addr>
               	cmpw	$0xfed4, <rip> # imm = 0xFED4
                                                # <addr>
               	jne	<addr>
               	movl	$0x6, %r8d
               	movzwq	(%rsi), %rax
               	movq	%rax, %r10
               	xorq	%r8, %r10
               	lock		cmpxchgw	%r10w, (%rsi)
               	jne	<addr>
               	movswq	%ax, %rax
               	cmpl	$0xfffffed4, %eax       # imm = 0xFFFFFED4
               	jne	<addr>
               	cmpw	$0xfed2, <rip> # imm = 0xFED2
                                                # <addr>
               	jne	<addr>
               	movw	%di, <rip> # <addr>
               	movzwl	%di, %eax
               	lock		cmpxchgw	%cx, (%rsi)
               	movswq	%ax, %rax
               	cmpl	$0xfffffed4, %eax       # imm = 0xFFFFFED4
               	jne	<addr>
               	cmpw	$0x9, <rip> # <addr>
               	jne	<addr>
               	movl	$0x8, %r9d
               	movzwl	%di, %eax
               	lock		cmpxchgw	%r9w, (%rsi)
               	movswq	%ax, %rax
               	cmpl	$0x9, %eax
               	jne	<addr>
               	cmpw	$0x9, <rip> # <addr>
               	jne	<addr>
               	movzwl	%cx, %eax
               	lock		cmpxchgw	%di, (%rsi)
               	cmpl	$0x9, %eax
               	jne	<addr>
               	cmpw	$0xfed4, <rip> # imm = 0xFED4
                                                # <addr>
               	jne	<addr>
               	movzwl	%cx, %eax
               	lock		cmpxchgw	%r9w, (%rsi)
               	cmpl	$0x9, %eax
               	je	<addr>
               	cmpw	$0xfed4, <rip> # imm = 0xFED4
                                                # <addr>
               	jne	<addr>
               	movl	$0x7, %eax
               	xchgw	%ax, (%rsi)
               	movswq	%ax, %rax
               	cmpl	$0xfffffed4, %eax       # imm = 0xFFFFFED4
               	jne	<addr>
               	cmpw	$0x7, <rip> # <addr>
               	jne	<addr>
               	xorl	%eax, %eax
               	movw	%ax, (%rsi)
               	cmpw	$0x0, <rip> # <addr>
               	jne	<addr>
               	leaq	<rip>, %rsi # <addr>
               	movl	$0xfde8, %edi           # imm = 0xFDE8
               	movw	%di, <rip> # <addr>
               	movq	%rdx, %rax
               	lock		xaddw	%ax, (%rsi)
               	andl	$0xffff, %eax           # imm = 0xFFFF
               	cmpl	$0xfde8, %eax           # imm = 0xFDE8
               	jne	<addr>
               	cmpw	$0xfdeb, <rip> # imm = 0xFDEB
                                                # <addr>
               	je	<addr>
               	movl	$0x93, %eax
               	jmp	<addr>
               	movw	%di, <rip> # <addr>
               	movq	%rdx, %rax
               	negq	%rax
               	lock		xaddw	%ax, (%rsi)
               	andl	$0xffff, %eax           # imm = 0xFFFF
               	cmpl	$0xfde8, %eax           # imm = 0xFDE8
               	jne	<addr>
               	cmpw	$0xfde5, <rip> # imm = 0xFDE5
                                                # <addr>
               	jne	<addr>
               	movw	%di, <rip> # <addr>
               	movzwq	(%rsi), %rax
               	movq	%rax, %r10
               	andq	%r8, %r10
               	lock		cmpxchgw	%r10w, (%rsi)
               	jne	<addr>
               	andl	$0xffff, %eax           # imm = 0xFFFF
               	cmpl	$0xfde8, %eax           # imm = 0xFDE8
               	jne	<addr>
               	cmpw	$0x0, <rip> # <addr>
               	jne	<addr>
               	movw	%di, <rip> # <addr>
               	movzwq	(%rsi), %rax
               	movq	%rax, %r10
               	orq	%r8, %r10
               	lock		cmpxchgw	%r10w, (%rsi)
               	jne	<addr>
               	andl	$0xffff, %eax           # imm = 0xFFFF
               	cmpl	$0xfde8, %eax           # imm = 0xFDE8
               	jne	<addr>
               	cmpw	$0xfdee, <rip> # imm = 0xFDEE
                                                # <addr>
               	jne	<addr>
               	movw	%di, <rip> # <addr>
               	movzwq	(%rsi), %rax
               	movq	%rax, %r10
               	xorq	%r8, %r10
               	lock		cmpxchgw	%r10w, (%rsi)
               	jne	<addr>
               	andl	$0xffff, %eax           # imm = 0xFFFF
               	cmpl	$0xfde8, %eax           # imm = 0xFDE8
               	jne	<addr>
               	cmpw	$0xfdee, <rip> # imm = 0xFDEE
                                                # <addr>
               	jne	<addr>
               	movw	%di, <rip> # <addr>
               	movq	%rcx, %rax
               	xchgw	%ax, (%rsi)
               	andl	$0xffff, %eax           # imm = 0xFFFF
               	cmpl	$0xfde8, %eax           # imm = 0xFDE8
               	jne	<addr>
               	cmpw	$0x9, <rip> # <addr>
               	jne	<addr>
               	movw	%di, <rip> # <addr>
               	movq	%rdx, %rax
               	lock		xaddw	%ax, (%rsi)
               	andl	$0xffff, %eax           # imm = 0xFFFF
               	addl	$0x3, %eax
               	andl	$0xffff, %eax           # imm = 0xFFFF
               	cmpl	$0xfdeb, %eax           # imm = 0xFDEB
               	jne	<addr>
               	cmpw	$0xfdeb, <rip> # imm = 0xFDEB
                                                # <addr>
               	jne	<addr>
               	movw	%di, <rip> # <addr>
               	movq	%rdx, %rax
               	negq	%rax
               	lock		xaddw	%ax, (%rsi)
               	andl	$0xffff, %eax           # imm = 0xFFFF
               	subl	$0x3, %eax
               	andl	$0xffff, %eax           # imm = 0xFFFF
               	cmpl	$0xfde5, %eax           # imm = 0xFDE5
               	jne	<addr>
               	cmpw	$0xfde5, <rip> # imm = 0xFDE5
                                                # <addr>
               	jne	<addr>
               	movw	%di, <rip> # <addr>
               	movzwq	(%rsi), %rax
               	movq	%rax, %r10
               	andq	%r8, %r10
               	lock		cmpxchgw	%r10w, (%rsi)
               	jne	<addr>
               	andl	$0xffff, %eax           # imm = 0xFFFF
               	andl	%r8d, %eax
               	testl	%eax, %eax
               	jne	<addr>
               	cmpw	$0x0, <rip> # <addr>
               	jne	<addr>
               	movw	%di, <rip> # <addr>
               	movzwq	(%rsi), %rax
               	movq	%rax, %r10
               	orq	%r8, %r10
               	lock		cmpxchgw	%r10w, (%rsi)
               	jne	<addr>
               	andl	$0xffff, %eax           # imm = 0xFFFF
               	orl	%r8d, %eax
               	cmpl	$0xfdee, %eax           # imm = 0xFDEE
               	jne	<addr>
               	cmpw	$0xfdee, <rip> # imm = 0xFDEE
                                                # <addr>
               	jne	<addr>
               	movw	%di, <rip> # <addr>
               	movzwq	(%rsi), %rax
               	movq	%rax, %r10
               	xorq	%r8, %r10
               	lock		cmpxchgw	%r10w, (%rsi)
               	jne	<addr>
               	andl	$0xffff, %eax           # imm = 0xFFFF
               	xorl	%r8d, %eax
               	cmpl	$0xfdee, %eax           # imm = 0xFDEE
               	jne	<addr>
               	cmpw	$0xfdee, <rip> # imm = 0xFDEE
                                                # <addr>
               	jne	<addr>
               	movw	%di, <rip> # <addr>
               	lock		addw	%dx, (%rsi)
               	lock		subw	$0x1, (%rsi)
               	cmpw	$0xfdea, <rip> # imm = 0xFDEA
                                                # <addr>
               	jne	<addr>
               	movw	%di, <rip> # <addr>
               	lock		andw	$0xe, (%rsi)
               	lock		orw	$0x1, (%rsi)
               	lock		xorw	%dx, (%rsi)
               	cmpw	$0xa, <rip> # <addr>
               	jne	<addr>
               	movw	%di, <rip> # <addr>
               	movl	$0x5, %eax
               	movq	%rax, %r10
               	xchgw	%r10w, (%rsi)
               	cmpw	$0x5, <rip> # <addr>
               	jne	<addr>
               	movw	%di, <rip> # <addr>
               	movzwl	%di, %eax
               	lock		cmpxchgw	%cx, (%rsi)
               	cmpl	%edi, %eax
               	jne	<addr>
               	cmpw	$0x9, <rip> # <addr>
               	jne	<addr>
               	movw	%di, <rip> # <addr>
               	movl	$0xfde9, %r8d           # imm = 0xFDE9
               	movzwl	%r8w, %eax
               	lock		cmpxchgw	%cx, (%rsi)
               	cmpl	%r8d, %eax
               	je	<addr>
               	cmpw	$0xfde8, <rip> # imm = 0xFDE8
                                                # <addr>
               	jne	<addr>
               	cmpl	$0xfde8, %eax           # imm = 0xFDE8
               	jne	<addr>
               	movw	%di, <rip> # <addr>
               	movzwl	%r8w, %eax
               	lock		cmpxchgw	%cx, (%rsi)
               	cmpl	%r8d, %eax
               	je	<addr>
               	cmpw	$0xfde8, <rip> # imm = 0xFDE8
                                                # <addr>
               	jne	<addr>
               	cmpl	$0xfde8, %eax           # imm = 0xFDE8
               	jne	<addr>
               	movw	%di, <rip> # <addr>
               	movw	%di, <rip> # <addr>
               	movzwl	%di, %eax
               	lock		cmpxchgw	%cx, (%rsi)
               	cmpl	%edi, %eax
               	jne	<addr>
               	cmpw	$0x9, <rip> # <addr>
               	jne	<addr>
               	cmpw	$0xfde8, <rip> # imm = 0xFDE8
                                                # <addr>
               	jne	<addr>
               	movw	%di, <rip> # <addr>
               	movw	%r8w, <rip> # <addr>
               	movzwl	%r8w, %eax
               	lock		cmpxchgw	%cx, (%rsi)
               	cmpl	%r8d, %eax
               	sete	%r9b
               	movzbq	%r9b, %r9
               	testq	%r9, %r9
               	je	<addr>
               	testl	%r9d, %r9d
               	jne	<addr>
               	cmpw	$0xfde8, <rip> # imm = 0xFDE8
                                                # <addr>
               	jne	<addr>
               	cmpw	$0xfde8, <rip> # imm = 0xFDE8
                                                # <addr>
               	jne	<addr>
               	movw	%di, (%rsi)
               	movzwq	(%rsi), %rax
               	cmpl	$0xfde8, %eax           # imm = 0xFDE8
               	jne	<addr>
               	movw	%r8w, (%rsi)
               	movzwq	(%rsi), %rax
               	cmpl	$0xfde9, %eax           # imm = 0xFDE9
               	jne	<addr>
               	movzwq	(%rsi), %rax
               	cmpl	$0xfde9, %eax           # imm = 0xFDE9
               	jne	<addr>
               	movq	%rdi, %r10
               	xchgw	%r10w, (%rsi)
               	movzwq	(%rsi), %rax
               	cmpl	$0xfde8, %eax           # imm = 0xFDE8
               	jne	<addr>
               	movq	%rdx, %rax
               	lock		xaddw	%ax, (%rsi)
               	andl	$0xffff, %eax           # imm = 0xFFFF
               	cmpl	$0xfde8, %eax           # imm = 0xFDE8
               	jne	<addr>
               	cmpw	$0xfdeb, <rip> # imm = 0xFDEB
                                                # <addr>
               	jne	<addr>
               	movq	%rdx, %rax
               	negq	%rax
               	lock		xaddw	%ax, (%rsi)
               	andl	$0xffff, %eax           # imm = 0xFFFF
               	subl	$0x3, %eax
               	andl	$0xffff, %eax           # imm = 0xFFFF
               	cmpl	$0xfde8, %eax           # imm = 0xFDE8
               	jne	<addr>
               	cmpw	$0xfde8, <rip> # imm = 0xFDE8
                                                # <addr>
               	jne	<addr>
               	movl	$0x6, %r8d
               	movzwq	(%rsi), %rax
               	movq	%rax, %r10
               	xorq	%r8, %r10
               	lock		cmpxchgw	%r10w, (%rsi)
               	jne	<addr>
               	andl	$0xffff, %eax           # imm = 0xFFFF
               	cmpl	$0xfde8, %eax           # imm = 0xFDE8
               	jne	<addr>
               	cmpw	$0xfdee, <rip> # imm = 0xFDEE
                                                # <addr>
               	jne	<addr>
               	movw	%di, <rip> # <addr>
               	movzwl	%di, %eax
               	lock		cmpxchgw	%cx, (%rsi)
               	cmpl	$0xfde8, %eax           # imm = 0xFDE8
               	jne	<addr>
               	cmpw	$0x9, <rip> # <addr>
               	jne	<addr>
               	movl	$0x8, %r9d
               	movzwl	%di, %eax
               	lock		cmpxchgw	%r9w, (%rsi)
               	cmpl	$0x9, %eax
               	jne	<addr>
               	cmpw	$0x9, <rip> # <addr>
               	jne	<addr>
               	movzwl	%cx, %eax
               	lock		cmpxchgw	%di, (%rsi)
               	cmpl	$0x9, %eax
               	jne	<addr>
               	cmpw	$0xfde8, <rip> # imm = 0xFDE8
                                                # <addr>
               	jne	<addr>
               	movzwl	%cx, %eax
               	lock		cmpxchgw	%r9w, (%rsi)
               	cmpl	$0x9, %eax
               	je	<addr>
               	cmpw	$0xfde8, <rip> # imm = 0xFDE8
                                                # <addr>
               	jne	<addr>
               	movl	$0x7, %eax
               	xchgw	%ax, (%rsi)
               	andl	$0xffff, %eax           # imm = 0xFFFF
               	cmpl	$0xfde8, %eax           # imm = 0xFDE8
               	jne	<addr>
               	cmpw	$0x7, <rip> # <addr>
               	jne	<addr>
               	xorl	%eax, %eax
               	movw	%ax, (%rsi)
               	cmpw	$0x0, <rip> # <addr>
               	jne	<addr>
               	leaq	<rip>, %rsi # <addr>
               	movq	$-0x11170, %rdi         # imm = 0xFFFEEE90
               	movl	%edi, <rip> # <addr>
               	movq	%rdx, %rax
               	lock
               	xaddl	%eax, (%rsi)
               	cmpl	$0xfffeee90, %eax       # imm = 0xFFFEEE90
               	jne	<addr>
               	cmpl	$0xfffeee93, <rip> # imm = 0xFFFEEE93
                                                # <addr>
               	je	<addr>
               	movl	$0x8e, %eax
               	jmp	<addr>
               	movl	%edi, <rip> # <addr>
               	movq	%rdx, %rax
               	negq	%rax
               	lock
               	xaddl	%eax, (%rsi)
               	cmpl	$0xfffeee90, %eax       # imm = 0xFFFEEE90
               	jne	<addr>
               	cmpl	$0xfffeee8d, <rip> # imm = 0xFFFEEE8D
                                                # <addr>
               	jne	<addr>
               	movl	%edi, <rip> # <addr>
               	movl	(%rsi), %eax
               	movq	%rax, %r10
               	andq	%r8, %r10
               	lock
               	cmpxchgl	%r10d, (%rsi)
               	jne	<addr>
               	cmpl	$0xfffeee90, %eax       # imm = 0xFFFEEE90
               	jne	<addr>
               	cmpl	$0x0, <rip> # <addr>
               	jne	<addr>
               	movl	%edi, <rip> # <addr>
               	movl	(%rsi), %eax
               	movq	%rax, %r10
               	orq	%r8, %r10
               	lock
               	cmpxchgl	%r10d, (%rsi)
               	jne	<addr>
               	cmpl	$0xfffeee90, %eax       # imm = 0xFFFEEE90
               	jne	<addr>
               	cmpl	$0xfffeee96, <rip> # imm = 0xFFFEEE96
                                                # <addr>
               	jne	<addr>
               	movl	%edi, <rip> # <addr>
               	movl	(%rsi), %eax
               	movq	%rax, %r10
               	xorq	%r8, %r10
               	lock
               	cmpxchgl	%r10d, (%rsi)
               	jne	<addr>
               	cmpl	$0xfffeee90, %eax       # imm = 0xFFFEEE90
               	jne	<addr>
               	cmpl	$0xfffeee96, <rip> # imm = 0xFFFEEE96
                                                # <addr>
               	jne	<addr>
               	movl	%edi, <rip> # <addr>
               	movq	%rcx, %rax
               	xchgl	%eax, (%rsi)
               	cmpl	$0xfffeee90, %eax       # imm = 0xFFFEEE90
               	jne	<addr>
               	cmpl	$0x9, <rip> # <addr>
               	jne	<addr>
               	movl	%edi, <rip> # <addr>
               	movq	%rdx, %rax
               	lock
               	xaddl	%eax, (%rsi)
               	addl	$0x3, %eax
               	cmpl	$0xfffeee93, %eax       # imm = 0xFFFEEE93
               	jne	<addr>
               	cmpl	$0xfffeee93, <rip> # imm = 0xFFFEEE93
                                                # <addr>
               	jne	<addr>
               	movl	%edi, <rip> # <addr>
               	movq	%rdx, %rax
               	negq	%rax
               	lock
               	xaddl	%eax, (%rsi)
               	subl	$0x3, %eax
               	cmpl	$0xfffeee8d, %eax       # imm = 0xFFFEEE8D
               	jne	<addr>
               	cmpl	$0xfffeee8d, <rip> # imm = 0xFFFEEE8D
                                                # <addr>
               	jne	<addr>
               	movl	%edi, <rip> # <addr>
               	movl	(%rsi), %eax
               	movq	%rax, %r10
               	andq	%r8, %r10
               	lock
               	cmpxchgl	%r10d, (%rsi)
               	jne	<addr>
               	andl	%r8d, %eax
               	testl	%eax, %eax
               	jne	<addr>
               	cmpl	$0x0, <rip> # <addr>
               	jne	<addr>
               	movl	%edi, <rip> # <addr>
               	movl	(%rsi), %eax
               	movq	%rax, %r10
               	orq	%r8, %r10
               	lock
               	cmpxchgl	%r10d, (%rsi)
               	jne	<addr>
               	orl	%r8d, %eax
               	cmpl	$0xfffeee96, %eax       # imm = 0xFFFEEE96
               	jne	<addr>
               	cmpl	$0xfffeee96, <rip> # imm = 0xFFFEEE96
                                                # <addr>
               	jne	<addr>
               	movl	%edi, <rip> # <addr>
               	movl	(%rsi), %eax
               	movq	%rax, %r10
               	xorq	%r8, %r10
               	lock
               	cmpxchgl	%r10d, (%rsi)
               	jne	<addr>
               	xorl	%r8d, %eax
               	cmpl	$0xfffeee96, %eax       # imm = 0xFFFEEE96
               	jne	<addr>
               	cmpl	$0xfffeee96, <rip> # imm = 0xFFFEEE96
                                                # <addr>
               	jne	<addr>
               	movl	%edi, <rip> # <addr>
               	lock
               	addl	%edx, (%rsi)
               	lock
               	subl	$0x1, (%rsi)
               	cmpl	$0xfffeee92, <rip> # imm = 0xFFFEEE92
                                                # <addr>
               	jne	<addr>
               	movl	%edi, <rip> # <addr>
               	lock
               	andl	$0xe, (%rsi)
               	lock
               	orl	$0x1, (%rsi)
               	lock
               	xorl	%edx, (%rsi)
               	cmpl	$0x2, <rip> # <addr>
               	jne	<addr>
               	movl	%edi, <rip> # <addr>
               	movl	$0x5, %eax
               	movq	%rax, %r10
               	xchgl	%r10d, (%rsi)
               	cmpl	$0x5, <rip> # <addr>
               	jne	<addr>
               	movl	%edi, <rip> # <addr>
               	movl	%edi, %eax
               	lock
               	cmpxchgl	%ecx, (%rsi)
               	cmpl	$0xfffeee90, %eax       # imm = 0xFFFEEE90
               	jne	<addr>
               	cmpl	$0x9, <rip> # <addr>
               	jne	<addr>
               	movl	%edi, <rip> # <addr>
               	movq	$-0x1116f, %r8          # imm = 0xFFFEEE91
               	movl	%r8d, %eax
               	lock
               	cmpxchgl	%ecx, (%rsi)
               	cmpl	$0xfffeee91, %eax       # imm = 0xFFFEEE91
               	je	<addr>
               	cmpl	$0xfffeee90, <rip> # imm = 0xFFFEEE90
                                                # <addr>
               	jne	<addr>
               	cmpl	$0xfffeee90, %eax       # imm = 0xFFFEEE90
               	jne	<addr>
               	movl	%edi, <rip> # <addr>
               	movl	%r8d, %eax
               	lock
               	cmpxchgl	%ecx, (%rsi)
               	cmpl	$0xfffeee91, %eax       # imm = 0xFFFEEE91
               	je	<addr>
               	cmpl	$0xfffeee90, <rip> # imm = 0xFFFEEE90
                                                # <addr>
               	jne	<addr>
               	cmpl	$0xfffeee90, %eax       # imm = 0xFFFEEE90
               	jne	<addr>
               	movl	%edi, <rip> # <addr>
               	movl	%edi, <rip> # <addr>
               	movl	%edi, %eax
               	lock
               	cmpxchgl	%ecx, (%rsi)
               	cmpl	$0xfffeee90, %eax       # imm = 0xFFFEEE90
               	jne	<addr>
               	cmpl	$0x9, <rip> # <addr>
               	jne	<addr>
               	cmpl	$0xfffeee90, <rip> # imm = 0xFFFEEE90
                                                # <addr>
               	jne	<addr>
               	movl	%edi, <rip> # <addr>
               	movl	%r8d, <rip> # <addr>
               	movl	%r8d, %eax
               	lock
               	cmpxchgl	%ecx, (%rsi)
               	cmpl	$0xfffeee91, %eax       # imm = 0xFFFEEE91
               	je	<addr>
               	movl	%eax, <rip> # <addr>
               	cmpl	$0xfffeee90, <rip> # imm = 0xFFFEEE90
                                                # <addr>
               	jne	<addr>
               	cmpl	$0xfffeee90, %eax       # imm = 0xFFFEEE90
               	jne	<addr>
               	movl	%edi, (%rsi)
               	movl	(%rsi), %eax
               	cmpl	$0xfffeee90, %eax       # imm = 0xFFFEEE90
               	jne	<addr>
               	movl	%r8d, (%rsi)
               	movl	(%rsi), %eax
               	cmpl	$0xfffeee91, %eax       # imm = 0xFFFEEE91
               	jne	<addr>
               	movl	(%rsi), %eax
               	cmpl	$0xfffeee91, %eax       # imm = 0xFFFEEE91
               	jne	<addr>
               	movq	%rdi, %r10
               	xchgl	%r10d, (%rsi)
               	movl	(%rsi), %eax
               	cmpl	$0xfffeee90, %eax       # imm = 0xFFFEEE90
               	jne	<addr>
               	movq	%rdx, %rax
               	lock
               	xaddl	%eax, (%rsi)
               	cmpl	$0xfffeee90, %eax       # imm = 0xFFFEEE90
               	jne	<addr>
               	cmpl	$0xfffeee93, <rip> # imm = 0xFFFEEE93
                                                # <addr>
               	jne	<addr>
               	movq	%rdx, %rax
               	negq	%rax
               	lock
               	xaddl	%eax, (%rsi)
               	subl	$0x3, %eax
               	cmpl	$0xfffeee90, %eax       # imm = 0xFFFEEE90
               	jne	<addr>
               	cmpl	$0xfffeee90, <rip> # imm = 0xFFFEEE90
                                                # <addr>
               	jne	<addr>
               	movl	$0x6, %r8d
               	movl	(%rsi), %eax
               	movq	%rax, %r10
               	xorq	%r8, %r10
               	lock
               	cmpxchgl	%r10d, (%rsi)
               	jne	<addr>
               	cmpl	$0xfffeee90, %eax       # imm = 0xFFFEEE90
               	jne	<addr>
               	cmpl	$0xfffeee96, <rip> # imm = 0xFFFEEE96
                                                # <addr>
               	jne	<addr>
               	movl	%edi, <rip> # <addr>
               	movl	%edi, %eax
               	lock
               	cmpxchgl	%ecx, (%rsi)
               	cmpl	$0xfffeee90, %eax       # imm = 0xFFFEEE90
               	jne	<addr>
               	cmpl	$0x9, <rip> # <addr>
               	jne	<addr>
               	movl	$0x8, %r9d
               	movl	%edi, %eax
               	lock
               	cmpxchgl	%r9d, (%rsi)
               	cmpl	$0x9, %eax
               	jne	<addr>
               	cmpl	$0x9, <rip> # <addr>
               	jne	<addr>
               	movl	%ecx, %eax
               	lock
               	cmpxchgl	%edi, (%rsi)
               	cmpl	$0x9, %eax
               	jne	<addr>
               	cmpl	$0xfffeee90, <rip> # imm = 0xFFFEEE90
                                                # <addr>
               	jne	<addr>
               	movl	%ecx, %eax
               	lock
               	cmpxchgl	%r9d, (%rsi)
               	cmpl	$0x9, %eax
               	je	<addr>
               	cmpl	$0xfffeee90, <rip> # imm = 0xFFFEEE90
                                                # <addr>
               	jne	<addr>
               	movl	$0x7, %eax
               	xchgl	%eax, (%rsi)
               	cmpl	$0xfffeee90, %eax       # imm = 0xFFFEEE90
               	jne	<addr>
               	cmpl	$0x7, <rip> # <addr>
               	jne	<addr>
               	xorl	%eax, %eax
               	movl	%eax, (%rsi)
               	cmpl	$0x0, <rip> # <addr>
               	jne	<addr>
               	leaq	<rip>, %rsi # <addr>
               	movl	$0xee6b2800, %edi       # imm = 0xEE6B2800
               	movl	%edi, <rip> # <addr>
               	movq	%rdx, %rax
               	lock
               	xaddl	%eax, (%rsi)
               	cmpl	$0xee6b2800, %eax       # imm = 0xEE6B2800
               	jne	<addr>
               	cmpl	$0xee6b2803, <rip> # imm = 0xEE6B2803
                                                # <addr>
               	je	<addr>
               	movl	$0x94, %eax
               	jmp	<addr>
               	movl	%edi, <rip> # <addr>
               	movq	%rdx, %rax
               	negq	%rax
               	lock
               	xaddl	%eax, (%rsi)
               	cmpl	$0xee6b2800, %eax       # imm = 0xEE6B2800
               	jne	<addr>
               	cmpl	$0xee6b27fd, <rip> # imm = 0xEE6B27FD
                                                # <addr>
               	jne	<addr>
               	movl	%edi, <rip> # <addr>
               	movl	(%rsi), %eax
               	movq	%rax, %r10
               	andq	%r8, %r10
               	lock
               	cmpxchgl	%r10d, (%rsi)
               	jne	<addr>
               	cmpl	$0xee6b2800, %eax       # imm = 0xEE6B2800
               	jne	<addr>
               	cmpl	$0x0, <rip> # <addr>
               	jne	<addr>
               	movl	%edi, <rip> # <addr>
               	movl	(%rsi), %eax
               	movq	%rax, %r10
               	orq	%r8, %r10
               	lock
               	cmpxchgl	%r10d, (%rsi)
               	jne	<addr>
               	cmpl	$0xee6b2800, %eax       # imm = 0xEE6B2800
               	jne	<addr>
               	cmpl	$0xee6b2806, <rip> # imm = 0xEE6B2806
                                                # <addr>
               	jne	<addr>
               	movl	%edi, <rip> # <addr>
               	movl	(%rsi), %eax
               	movq	%rax, %r10
               	xorq	%r8, %r10
               	lock
               	cmpxchgl	%r10d, (%rsi)
               	jne	<addr>
               	cmpl	$0xee6b2800, %eax       # imm = 0xEE6B2800
               	jne	<addr>
               	cmpl	$0xee6b2806, <rip> # imm = 0xEE6B2806
                                                # <addr>
               	jne	<addr>
               	movl	%edi, <rip> # <addr>
               	movq	%rcx, %rax
               	xchgl	%eax, (%rsi)
               	cmpl	$0xee6b2800, %eax       # imm = 0xEE6B2800
               	jne	<addr>
               	cmpl	$0x9, <rip> # <addr>
               	jne	<addr>
               	movl	%edi, <rip> # <addr>
               	movq	%rdx, %rax
               	lock
               	xaddl	%eax, (%rsi)
               	addl	$0x3, %eax
               	cmpl	$0xee6b2803, %eax       # imm = 0xEE6B2803
               	jne	<addr>
               	cmpl	$0xee6b2803, <rip> # imm = 0xEE6B2803
                                                # <addr>
               	jne	<addr>
               	movl	%edi, <rip> # <addr>
               	movq	%rdx, %rax
               	negq	%rax
               	lock
               	xaddl	%eax, (%rsi)
               	subl	$0x3, %eax
               	cmpl	$0xee6b27fd, %eax       # imm = 0xEE6B27FD
               	jne	<addr>
               	cmpl	$0xee6b27fd, <rip> # imm = 0xEE6B27FD
                                                # <addr>
               	jne	<addr>
               	movl	%edi, <rip> # <addr>
               	movl	(%rsi), %eax
               	movq	%rax, %r10
               	andq	%r8, %r10
               	lock
               	cmpxchgl	%r10d, (%rsi)
               	jne	<addr>
               	andl	%r8d, %eax
               	testl	%eax, %eax
               	jne	<addr>
               	cmpl	$0x0, <rip> # <addr>
               	jne	<addr>
               	movl	%edi, <rip> # <addr>
               	movl	(%rsi), %eax
               	movq	%rax, %r10
               	orq	%r8, %r10
               	lock
               	cmpxchgl	%r10d, (%rsi)
               	jne	<addr>
               	orl	%r8d, %eax
               	cmpl	$0xee6b2806, %eax       # imm = 0xEE6B2806
               	jne	<addr>
               	cmpl	$0xee6b2806, <rip> # imm = 0xEE6B2806
                                                # <addr>
               	jne	<addr>
               	movl	%edi, <rip> # <addr>
               	movl	(%rsi), %eax
               	movq	%rax, %r10
               	xorq	%r8, %r10
               	lock
               	cmpxchgl	%r10d, (%rsi)
               	jne	<addr>
               	xorl	%r8d, %eax
               	cmpl	$0xee6b2806, %eax       # imm = 0xEE6B2806
               	jne	<addr>
               	cmpl	$0xee6b2806, <rip> # imm = 0xEE6B2806
                                                # <addr>
               	jne	<addr>
               	movl	%edi, <rip> # <addr>
               	lock
               	addl	%edx, (%rsi)
               	lock
               	subl	$0x1, (%rsi)
               	cmpl	$0xee6b2802, <rip> # imm = 0xEE6B2802
                                                # <addr>
               	jne	<addr>
               	movl	%edi, <rip> # <addr>
               	lock
               	andl	$0xe, (%rsi)
               	lock
               	orl	$0x1, (%rsi)
               	lock
               	xorl	%edx, (%rsi)
               	cmpl	$0x2, <rip> # <addr>
               	jne	<addr>
               	movl	%edi, <rip> # <addr>
               	movl	$0x5, %eax
               	movq	%rax, %r10
               	xchgl	%r10d, (%rsi)
               	cmpl	$0x5, <rip> # <addr>
               	jne	<addr>
               	movl	%edi, <rip> # <addr>
               	movl	%edi, %eax
               	lock
               	cmpxchgl	%ecx, (%rsi)
               	cmpl	%edi, %eax
               	jne	<addr>
               	cmpl	$0x9, <rip> # <addr>
               	jne	<addr>
               	movl	%edi, <rip> # <addr>
               	movl	$0xee6b2801, %r8d       # imm = 0xEE6B2801
               	movl	%r8d, %eax
               	lock
               	cmpxchgl	%ecx, (%rsi)
               	cmpl	%r8d, %eax
               	je	<addr>
               	cmpl	$0xee6b2800, <rip> # imm = 0xEE6B2800
                                                # <addr>
               	jne	<addr>
               	cmpl	$0xee6b2800, %eax       # imm = 0xEE6B2800
               	jne	<addr>
               	movl	%edi, <rip> # <addr>
               	movl	%r8d, %eax
               	lock
               	cmpxchgl	%ecx, (%rsi)
               	cmpl	%r8d, %eax
               	je	<addr>
               	cmpl	$0xee6b2800, <rip> # imm = 0xEE6B2800
                                                # <addr>
               	jne	<addr>
               	cmpl	$0xee6b2800, %eax       # imm = 0xEE6B2800
               	jne	<addr>
               	movl	%edi, <rip> # <addr>
               	movl	%edi, <rip> # <addr>
               	movl	%edi, %eax
               	lock
               	cmpxchgl	%ecx, (%rsi)
               	cmpl	%edi, %eax
               	jne	<addr>
               	cmpl	$0x9, <rip> # <addr>
               	jne	<addr>
               	cmpl	$0xee6b2800, <rip> # imm = 0xEE6B2800
                                                # <addr>
               	jne	<addr>
               	movl	%edi, <rip> # <addr>
               	movl	%r8d, <rip> # <addr>
               	movl	%r8d, %eax
               	lock
               	cmpxchgl	%ecx, (%rsi)
               	cmpl	%r8d, %eax
               	sete	%r9b
               	movzbq	%r9b, %r9
               	testq	%r9, %r9
               	je	<addr>
               	testl	%r9d, %r9d
               	jne	<addr>
               	cmpl	$0xee6b2800, <rip> # imm = 0xEE6B2800
                                                # <addr>
               	jne	<addr>
               	cmpl	$0xee6b2800, <rip> # imm = 0xEE6B2800
                                                # <addr>
               	jne	<addr>
               	movl	%edi, (%rsi)
               	movl	(%rsi), %eax
               	cmpl	$0xee6b2800, %eax       # imm = 0xEE6B2800
               	jne	<addr>
               	movl	%r8d, (%rsi)
               	movl	(%rsi), %eax
               	cmpl	$0xee6b2801, %eax       # imm = 0xEE6B2801
               	jne	<addr>
               	movl	(%rsi), %eax
               	cmpl	$0xee6b2801, %eax       # imm = 0xEE6B2801
               	jne	<addr>
               	movq	%rdi, %r10
               	xchgl	%r10d, (%rsi)
               	movl	(%rsi), %eax
               	cmpl	$0xee6b2800, %eax       # imm = 0xEE6B2800
               	jne	<addr>
               	movq	%rdx, %rax
               	lock
               	xaddl	%eax, (%rsi)
               	cmpl	$0xee6b2800, %eax       # imm = 0xEE6B2800
               	jne	<addr>
               	cmpl	$0xee6b2803, <rip> # imm = 0xEE6B2803
                                                # <addr>
               	jne	<addr>
               	movq	%rdx, %rax
               	negq	%rax
               	lock
               	xaddl	%eax, (%rsi)
               	subl	$0x3, %eax
               	cmpl	$0xee6b2800, %eax       # imm = 0xEE6B2800
               	jne	<addr>
               	cmpl	$0xee6b2800, <rip> # imm = 0xEE6B2800
                                                # <addr>
               	jne	<addr>
               	movl	$0x6, %edx
               	movl	(%rsi), %eax
               	movq	%rax, %r10
               	xorq	%rdx, %r10
               	lock
               	cmpxchgl	%r10d, (%rsi)
               	jne	<addr>
               	cmpl	$0xee6b2800, %eax       # imm = 0xEE6B2800
               	jne	<addr>
               	cmpl	$0xee6b2806, <rip> # imm = 0xEE6B2806
                                                # <addr>
               	jne	<addr>
               	movl	%edi, <rip> # <addr>
               	movl	%edi, %eax
               	lock
               	cmpxchgl	%ecx, (%rsi)
               	cmpl	$0xee6b2800, %eax       # imm = 0xEE6B2800
               	jne	<addr>
               	cmpl	$0x9, <rip> # <addr>
               	jne	<addr>
               	movl	$0x8, %edx
               	movl	%edi, %eax
               	lock
               	cmpxchgl	%edx, (%rsi)
               	cmpl	$0x9, %eax
               	jne	<addr>
               	cmpl	$0x9, <rip> # <addr>
               	jne	<addr>
               	movl	%ecx, %eax
               	lock
               	cmpxchgl	%edi, (%rsi)
               	cmpl	$0x9, %eax
               	jne	<addr>
               	cmpl	$0xee6b2800, <rip> # imm = 0xEE6B2800
                                                # <addr>
               	jne	<addr>
               	movl	%ecx, %eax
               	lock
               	cmpxchgl	%edx, (%rsi)
               	cmpl	$0x9, %eax
               	je	<addr>
               	cmpl	$0xee6b2800, <rip> # imm = 0xEE6B2800
                                                # <addr>
               	jne	<addr>
               	movl	$0x7, %eax
               	xchgl	%eax, (%rsi)
               	cmpl	$0xee6b2800, %eax       # imm = 0xEE6B2800
               	jne	<addr>
               	cmpl	$0x7, <rip> # <addr>
               	jne	<addr>
               	xorl	%eax, %eax
               	movl	%eax, (%rsi)
               	cmpl	$0x0, <rip> # <addr>
               	jne	<addr>
               	callq	<addr>
               	testl	%eax, %eax
               	jne	<addr>
               	leaq	<rip>, %rcx # <addr>
               	movabsq	$-0x7000000000000000, %rdx # imm = 0x9000000000000000
               	movq	%rdx, <rip> # <addr>
               	movl	$0x3, %r8d
               	movq	%r8, %rax
               	lock
               	xaddq	%rax, (%rcx)
               	movabsq	$-0x7000000000000000, %r11 # imm = 0x9000000000000000
               	cmpq	%r11, %rax
               	jne	<addr>
               	movq	<rip>, %rax # <addr>
               	movabsq	$-0x6ffffffffffffffd, %r11 # imm = 0x9000000000000003
               	cmpq	%r11, %rax
               	je	<addr>
               	movl	$0x95, %eax
               	jmp	<addr>
               	movq	%rdx, <rip> # <addr>
               	movq	%r8, %rax
               	negq	%rax
               	lock
               	xaddq	%rax, (%rcx)
               	movabsq	$-0x7000000000000000, %r11 # imm = 0x9000000000000000
               	cmpq	%r11, %rax
               	jne	<addr>
               	movq	<rip>, %rax # <addr>
               	movabsq	$-0x7000000000000003, %r11 # imm = 0x8FFFFFFFFFFFFFFD
               	cmpq	%r11, %rax
               	jne	<addr>
               	movq	%rdx, <rip> # <addr>
               	movl	$0x6, %esi
               	movq	(%rcx), %rax
               	movq	%rax, %r10
               	andq	%rsi, %r10
               	lock
               	cmpxchgq	%r10, (%rcx)
               	jne	<addr>
               	movabsq	$-0x7000000000000000, %r11 # imm = 0x9000000000000000
               	cmpq	%r11, %rax
               	jne	<addr>
               	cmpq	$0x0, <rip> # <addr>
               	jne	<addr>
               	movq	%rdx, <rip> # <addr>
               	movq	(%rcx), %rax
               	movq	%rax, %r10
               	orq	%rsi, %r10
               	lock
               	cmpxchgq	%r10, (%rcx)
               	jne	<addr>
               	movabsq	$-0x7000000000000000, %r11 # imm = 0x9000000000000000
               	cmpq	%r11, %rax
               	jne	<addr>
               	movq	<rip>, %rax # <addr>
               	movabsq	$-0x6ffffffffffffffa, %r11 # imm = 0x9000000000000006
               	cmpq	%r11, %rax
               	jne	<addr>
               	movq	%rdx, <rip> # <addr>
               	movq	(%rcx), %rax
               	movq	%rax, %r10
               	xorq	%rsi, %r10
               	lock
               	cmpxchgq	%r10, (%rcx)
               	jne	<addr>
               	movabsq	$-0x7000000000000000, %r11 # imm = 0x9000000000000000
               	cmpq	%r11, %rax
               	jne	<addr>
               	movq	<rip>, %rax # <addr>
               	movabsq	$-0x6ffffffffffffffa, %r11 # imm = 0x9000000000000006
               	cmpq	%r11, %rax
               	jne	<addr>
               	movq	%rdx, <rip> # <addr>
               	movl	$0x9, %edi
               	movq	%rdi, %rax
               	xchgq	%rax, (%rcx)
               	movabsq	$-0x7000000000000000, %r11 # imm = 0x9000000000000000
               	cmpq	%r11, %rax
               	jne	<addr>
               	cmpq	$0x9, <rip> # <addr>
               	jne	<addr>
               	movq	%rdx, <rip> # <addr>
               	movq	%r8, %rax
               	lock
               	xaddq	%rax, (%rcx)
               	addq	$0x3, %rax
               	movabsq	$-0x6ffffffffffffffd, %r11 # imm = 0x9000000000000003
               	cmpq	%r11, %rax
               	jne	<addr>
               	movq	<rip>, %rax # <addr>
               	movabsq	$-0x6ffffffffffffffd, %r11 # imm = 0x9000000000000003
               	cmpq	%r11, %rax
               	jne	<addr>
               	movq	%rdx, <rip> # <addr>
               	movq	%r8, %rax
               	negq	%rax
               	lock
               	xaddq	%rax, (%rcx)
               	subq	$0x3, %rax
               	movabsq	$-0x7000000000000003, %r11 # imm = 0x8FFFFFFFFFFFFFFD
               	cmpq	%r11, %rax
               	jne	<addr>
               	movq	<rip>, %rax # <addr>
               	movabsq	$-0x7000000000000003, %r11 # imm = 0x8FFFFFFFFFFFFFFD
               	cmpq	%r11, %rax
               	jne	<addr>
               	movq	%rdx, <rip> # <addr>
               	movq	(%rcx), %rax
               	movq	%rax, %r10
               	andq	%rsi, %r10
               	lock
               	cmpxchgq	%r10, (%rcx)
               	jne	<addr>
               	andl	%esi, %eax
               	testl	%eax, %eax
               	jne	<addr>
               	cmpq	$0x0, <rip> # <addr>
               	jne	<addr>
               	movq	%rdx, <rip> # <addr>
               	movq	(%rcx), %rax
               	movq	%rax, %r10
               	orq	%rsi, %r10
               	lock
               	cmpxchgq	%r10, (%rcx)
               	jne	<addr>
               	orq	%rsi, %rax
               	movabsq	$-0x6ffffffffffffffa, %r11 # imm = 0x9000000000000006
               	cmpq	%r11, %rax
               	jne	<addr>
               	movq	<rip>, %rax # <addr>
               	movabsq	$-0x6ffffffffffffffa, %r11 # imm = 0x9000000000000006
               	cmpq	%r11, %rax
               	jne	<addr>
               	movq	%rdx, <rip> # <addr>
               	movq	(%rcx), %rax
               	movq	%rax, %r10
               	xorq	%rsi, %r10
               	lock
               	cmpxchgq	%r10, (%rcx)
               	jne	<addr>
               	xorq	%rsi, %rax
               	movabsq	$-0x6ffffffffffffffa, %r11 # imm = 0x9000000000000006
               	cmpq	%r11, %rax
               	jne	<addr>
               	movq	<rip>, %rax # <addr>
               	movabsq	$-0x6ffffffffffffffa, %r11 # imm = 0x9000000000000006
               	cmpq	%r11, %rax
               	jne	<addr>
               	movq	%rdx, <rip> # <addr>
               	lock
               	addq	%r8, (%rcx)
               	lock
               	subq	$0x1, (%rcx)
               	movq	<rip>, %rax # <addr>
               	movabsq	$-0x6ffffffffffffffe, %r11 # imm = 0x9000000000000002
               	cmpq	%r11, %rax
               	jne	<addr>
               	movq	%rdx, <rip> # <addr>
               	lock
               	andq	$0xe, (%rcx)
               	lock
               	orq	$0x1, (%rcx)
               	lock
               	xorq	%r8, (%rcx)
               	cmpq	$0x2, <rip> # <addr>
               	jne	<addr>
               	movq	%rdx, <rip> # <addr>
               	movl	$0x5, %eax
               	movq	%rax, %r10
               	xchgq	%r10, (%rcx)
               	cmpq	$0x5, <rip> # <addr>
               	jne	<addr>
               	movq	%rdx, <rip> # <addr>
               	movq	%rdx, %rax
               	lock
               	cmpxchgq	%rdi, (%rcx)
               	cmpq	%rdx, %rax
               	jne	<addr>
               	cmpq	$0x9, <rip> # <addr>
               	jne	<addr>
               	movq	%rdx, <rip> # <addr>
               	movabsq	$-0x6fffffffffffffff, %rsi # imm = 0x9000000000000001
               	movq	%rsi, %rax
               	lock
               	cmpxchgq	%rdi, (%rcx)
               	cmpq	%rsi, %rax
               	je	<addr>
               	movq	<rip>, %r9 # <addr>
               	movabsq	$-0x7000000000000000, %r11 # imm = 0x9000000000000000
               	cmpq	%r11, %r9
               	jne	<addr>
               	movabsq	$-0x7000000000000000, %r11 # imm = 0x9000000000000000
               	cmpq	%r11, %rax
               	jne	<addr>
               	movq	%rdx, <rip> # <addr>
               	movq	%rsi, %rax
               	lock
               	cmpxchgq	%rdi, (%rcx)
               	cmpq	%rsi, %rax
               	je	<addr>
               	movq	<rip>, %r9 # <addr>
               	movabsq	$-0x7000000000000000, %r11 # imm = 0x9000000000000000
               	cmpq	%r11, %r9
               	jne	<addr>
               	movabsq	$-0x7000000000000000, %r11 # imm = 0x9000000000000000
               	cmpq	%r11, %rax
               	jne	<addr>
               	movq	%rdx, <rip> # <addr>
               	movq	%rdx, <rip> # <addr>
               	movq	%rdx, %rax
               	lock
               	cmpxchgq	%rdi, (%rcx)
               	cmpq	%rdx, %rax
               	jne	<addr>
               	cmpq	$0x9, <rip> # <addr>
               	jne	<addr>
               	movq	<rip>, %rax # <addr>
               	movabsq	$-0x7000000000000000, %r11 # imm = 0x9000000000000000
               	cmpq	%r11, %rax
               	jne	<addr>
               	movq	%rdx, <rip> # <addr>
               	movq	%rsi, <rip> # <addr>
               	movq	%rsi, %rax
               	lock
               	cmpxchgq	%rdi, (%rcx)
               	cmpq	%rsi, %rax
               	sete	%r9b
               	movzbq	%r9b, %r9
               	testq	%r9, %r9
               	je	<addr>
               	testl	%r9d, %r9d
               	jne	<addr>
               	movq	<rip>, %rax # <addr>
               	movabsq	$-0x7000000000000000, %r11 # imm = 0x9000000000000000
               	cmpq	%r11, %rax
               	jne	<addr>
               	movq	<rip>, %rax # <addr>
               	movabsq	$-0x7000000000000000, %r11 # imm = 0x9000000000000000
               	cmpq	%r11, %rax
               	jne	<addr>
               	movq	%rdx, (%rcx)
               	movq	(%rcx), %rax
               	movabsq	$-0x7000000000000000, %r11 # imm = 0x9000000000000000
               	cmpq	%r11, %rax
               	jne	<addr>
               	movq	%rsi, (%rcx)
               	movq	(%rcx), %rax
               	movabsq	$-0x6fffffffffffffff, %r11 # imm = 0x9000000000000001
               	cmpq	%r11, %rax
               	jne	<addr>
               	movq	(%rcx), %rax
               	movabsq	$-0x6fffffffffffffff, %r11 # imm = 0x9000000000000001
               	cmpq	%r11, %rax
               	jne	<addr>
               	movq	%rdx, %r10
               	xchgq	%r10, (%rcx)
               	movq	(%rcx), %rax
               	movabsq	$-0x7000000000000000, %r11 # imm = 0x9000000000000000
               	cmpq	%r11, %rax
               	jne	<addr>
               	movq	%r8, %rax
               	lock
               	xaddq	%rax, (%rcx)
               	movabsq	$-0x7000000000000000, %r11 # imm = 0x9000000000000000
               	cmpq	%r11, %rax
               	jne	<addr>
               	movq	<rip>, %rax # <addr>
               	movabsq	$-0x6ffffffffffffffd, %r11 # imm = 0x9000000000000003
               	cmpq	%r11, %rax
               	jne	<addr>
               	movq	%r8, %rax
               	negq	%rax
               	lock
               	xaddq	%rax, (%rcx)
               	subq	$0x3, %rax
               	movabsq	$-0x7000000000000000, %r11 # imm = 0x9000000000000000
               	cmpq	%r11, %rax
               	jne	<addr>
               	movq	<rip>, %rax # <addr>
               	movabsq	$-0x7000000000000000, %r11 # imm = 0x9000000000000000
               	cmpq	%r11, %rax
               	jne	<addr>
               	movl	$0x6, %esi
               	movq	(%rcx), %rax
               	movq	%rax, %r10
               	xorq	%rsi, %r10
               	lock
               	cmpxchgq	%r10, (%rcx)
               	jne	<addr>
               	movabsq	$-0x7000000000000000, %r11 # imm = 0x9000000000000000
               	cmpq	%r11, %rax
               	jne	<addr>
               	movq	<rip>, %rax # <addr>
               	movabsq	$-0x6ffffffffffffffa, %r11 # imm = 0x9000000000000006
               	cmpq	%r11, %rax
               	jne	<addr>
               	movq	%rdx, <rip> # <addr>
               	movq	%rdx, %rax
               	lock
               	cmpxchgq	%rdi, (%rcx)
               	movabsq	$-0x7000000000000000, %r11 # imm = 0x9000000000000000
               	cmpq	%r11, %rax
               	jne	<addr>
               	cmpq	$0x9, <rip> # <addr>
               	jne	<addr>
               	movl	$0x8, %esi
               	movq	%rdx, %rax
               	lock
               	cmpxchgq	%rsi, (%rcx)
               	cmpq	$0x9, %rax
               	jne	<addr>
               	cmpq	$0x9, <rip> # <addr>
               	jne	<addr>
               	movq	%rdi, %rax
               	lock
               	cmpxchgq	%rdx, (%rcx)
               	cmpq	$0x9, %rax
               	jne	<addr>
               	movq	<rip>, %rax # <addr>
               	movabsq	$-0x7000000000000000, %r11 # imm = 0x9000000000000000
               	cmpq	%r11, %rax
               	jne	<addr>
               	movq	%rdi, %rax
               	lock
               	cmpxchgq	%rsi, (%rcx)
               	cmpq	$0x9, %rax
               	je	<addr>
               	movq	<rip>, %rax # <addr>
               	movabsq	$-0x7000000000000000, %r11 # imm = 0x9000000000000000
               	cmpq	%r11, %rax
               	jne	<addr>
               	movl	$0x7, %r8d
               	movq	%r8, %rax
               	xchgq	%rax, (%rcx)
               	movabsq	$-0x7000000000000000, %r11 # imm = 0x9000000000000000
               	cmpq	%r11, %rax
               	jne	<addr>
               	cmpq	$0x7, <rip> # <addr>
               	jne	<addr>
               	xorl	%esi, %esi
               	movq	%rsi, (%rcx)
               	cmpq	$0x0, <rip> # <addr>
               	jne	<addr>
               	leaq	<rip>, %rdi # <addr>
               	leaq	<rip>, %rcx # <addr>
               	movq	%rcx, <rip> # <addr>
               	leaq	0x4(%rcx), %rdx
               	movq	%rcx, %rax
               	lock
               	cmpxchgq	%rdx, (%rdi)
               	cmpq	%rcx, %rax
               	jne	<addr>
               	cmpq	%rdx, <rip> # <addr>
               	je	<addr>
               	movl	$0xa6, %eax
               	jmp	<addr>
               	movq	%rcx, %rax
               	lock
               	cmpxchgq	%rcx, (%rdi)
               	cmpq	%rcx, %rax
               	sete	%r9b
               	movzbq	%r9b, %r9
               	testq	%r9, %r9
               	je	<addr>
               	testl	%r9d, %r9d
               	jne	<addr>
               	movq	%rcx, %rax
               	cmpq	%rdx, %rax
               	je	<addr>
               	movl	$0xa7, %eax
               	jmp	<addr>
               	movq	%rcx, %rax
               	xchgq	%rax, (%rdi)
               	cmpq	%rdx, %rax
               	jne	<addr>
               	cmpq	%rcx, <rip> # <addr>
               	je	<addr>
               	movl	$0xa8, %eax
               	jmp	<addr>
               	leaq	<rip>, %rcx # <addr>
               	movl	$0xa, <rip> # <addr>
               	movl	$0x5, %r9d
               	movq	%r9, %rax
               	lock
               	xaddl	%eax, (%rcx)
               	cmpl	$0xa, %eax
               	jne	<addr>
               	movl	(%rcx), %eax
               	cmpl	$0xf, %eax
               	je	<addr>
               	movl	$0xab, %eax
               	jmp	<addr>
               	movl	$0x3, %eax
               	negq	%rax
               	lock
               	xaddl	%eax, (%rcx)
               	cmpl	$0xf, %eax
               	je	<addr>
               	movl	$0xac, %eax
               	jmp	<addr>
               	movl	$0x40, %edx
               	movl	(%rcx), %eax
               	movq	%rax, %r10
               	orq	%rdx, %r10
               	lock
               	cmpxchgl	%r10d, (%rcx)
               	jne	<addr>
               	cmpl	$0xc, %eax
               	je	<addr>
               	movl	$0xad, %eax
               	jmp	<addr>
               	movl	$0x48, %edx
               	movl	(%rcx), %eax
               	movq	%rax, %r10
               	andq	%rdx, %r10
               	lock
               	cmpxchgl	%r10d, (%rcx)
               	jne	<addr>
               	cmpl	$0x4c, %eax
               	je	<addr>
               	movl	$0xae, %eax
               	jmp	<addr>
               	movl	$0x1, %edx
               	movl	(%rcx), %eax
               	movq	%rax, %r10
               	xorq	%rdx, %r10
               	lock
               	cmpxchgl	%r10d, (%rcx)
               	jne	<addr>
               	cmpl	$0x48, %eax
               	je	<addr>
               	movl	$0xaf, %eax
               	jmp	<addr>
               	movq	$-0x1, %rdi
               	movq	%rdi, %rax
               	xchgl	%eax, (%rcx)
               	cmpl	$0x49, %eax
               	je	<addr>
               	movl	$0xb0, %eax
               	jmp	<addr>
               	movl	$0x4, %r10d
               	movq	%r9, (%rsp)
               	movl	%edi, %eax
               	lock
               	cmpxchgl	%r10d, (%rcx)
               	cmpl	$-0x1, %eax
               	movq	(%rsp), %r9
               	jne	<addr>
               	movl	(%rcx), %eax
               	cmpl	$0x4, %eax
               	je	<addr>
               	movl	$0xb2, %eax
               	jmp	<addr>
               	movl	%edi, %eax
               	lock
               	cmpxchgl	%r9d, (%rcx)
               	cmpl	$-0x1, %eax
               	jne	<addr>
               	movl	$0xb3, %eax
               	jmp	<addr>
               	cmpl	$0x4, %eax
               	jne	<addr>
               	leaq	<rip>, %rcx # <addr>
               	movabsq	$-0x12a05f200, %rdi     # imm = 0xFFFFFFFED5FA0E00
               	movq	%rdi, (%rcx)
               	movq	%rdi, %rax
               	lock
               	cmpxchgq	%r8, (%rcx)
               	cmpq	%rdi, %rax
               	jne	<addr>
               	movq	(%rcx), %rax
               	cmpq	$0x7, %rax
               	je	<addr>
               	movl	$0xb8, %eax
               	jmp	<addr>
               	leaq	<rip>, %rax # <addr>
               	movq	%rdx, %rcx
               	xchgb	%cl, (%rax)
               	movsbq	%cl, %rcx
               	testl	%ecx, %ecx
               	je	<addr>
               	movl	$0xbc, %eax
               	jmp	<addr>
               	movq	%rdx, %rcx
               	xchgb	%cl, (%rax)
               	movsbq	%cl, %rcx
               	testl	%ecx, %ecx
               	jne	<addr>
               	movl	$0xbd, %eax
               	jmp	<addr>
               	movb	%sil, (%rax)
               	movq	%rdx, %rcx
               	xchgb	%cl, (%rax)
               	movsbq	%cl, %rcx
               	testl	%ecx, %ecx
               	je	<addr>
               	movl	$0xbf, %eax
               	jmp	<addr>
               	movq	%rsi, %r10
               	xchgb	%r10b, (%rax)
               	leaq	<rip>, %rax # <addr>
               	movq	%rdx, %rcx
               	xchgb	%cl, (%rax)
               	testb	$-0x1, %cl
               	jne	<addr>
               	movq	%rdx, %rcx
               	xchgb	%cl, (%rax)
               	testb	$-0x1, %cl
               	jne	<addr>
               	movl	$0xc1, %eax
               	jmp	<addr>
               	leaq	<rip>, %rax # <addr>
               	movb	%sil, (%rax)
               	cmpb	$0x0, <rip> # <addr>
               	je	<addr>
               	movl	$0xc3, %eax
               	jmp	<addr>
               	movq	%rsi, %rax
               	addq	$0x18, %rsp
               	retq
               	movq	%rax, <rip> # <addr>
               	jmp	<addr>
               	movq	%rax, <rip> # <addr>
               	jmp	<addr>
               	movl	%eax, <rip> # <addr>
               	jmp	<addr>
               	movl	%eax, <rip> # <addr>
               	jmp	<addr>
               	movl	%eax, <rip> # <addr>
               	jmp	<addr>
               	movw	%ax, <rip> # <addr>
               	jmp	<addr>
               	movw	%ax, <rip> # <addr>
               	jmp	<addr>
               	movw	%ax, <rip> # <addr>
               	jmp	<addr>
               	movb	%al, <rip> # <addr>
               	jmp	<addr>
               	movb	%al, <rip> # <addr>
               	jmp	<addr>
