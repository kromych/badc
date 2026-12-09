
chacha20_block_on_a_local_array.x64:	file format elf64-x86-64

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

<chacha_block>:
               	subq	$0x78, %rsp
               	pushq	%r15
               	pushq	%r14
               	pushq	%r13
               	pushq	%r12
               	pushq	%rbp
               	pushq	%rbx
               	movq	%rdi, 0x38(%rsp)
               	leaq	0x60(%rsp), %rax
               	movups	(%rsi), %xmm14
               	movups	%xmm14, (%rax)
               	movups	0x10(%rsi), %xmm14
               	movups	%xmm14, 0x10(%rax)
               	movups	0x20(%rsi), %xmm14
               	movups	%xmm14, 0x20(%rax)
               	movups	0x30(%rsi), %xmm14
               	movups	%xmm14, 0x30(%rax)
               	xorl	%ecx, %ecx
               	movl	0x60(%rsp), %edx
               	movl	0x70(%rsp), %eax
               	leal	(%rdx,%rax), %esi
               	movl	0x90(%rsp), %edx
               	movl	%esi, %r8d
               	xorq	%r8, %rdx
               	rorl	$0x10, %edx
               	movl	%edx, %r8d
               	addl	0x80(%rsp), %r8d
               	movl	%r8d, %r9d
               	xorq	%r9, %rax
               	rorl	$0x14, %eax
               	leal	(%rsi,%rax), %r14d
               	movl	%edx, %edx
               	movl	%r14d, %esi
               	xorq	%rsi, %rdx
               	rorl	$0x18, %edx
               	leal	(%r8,%rdx), %r15d
               	movl	%eax, %eax
               	movl	%r15d, %esi
               	xorq	%rsi, %rax
               	rorl	$0x19, %eax
               	movl	0x64(%rsp), %esi
               	movl	%esi, %r9d
               	addl	0x74(%rsp), %r9d
               	movl	0x94(%rsp), %esi
               	movl	%r9d, %r8d
               	xorq	%r8, %rsi
               	rorl	$0x10, %esi
               	movl	%esi, %r10d
               	addl	0x84(%rsp), %r10d
               	movl	0x74(%rsp), %r8d
               	movl	%r10d, %r11d
               	xorq	%r11, %r8
               	rorl	$0x14, %r8d
               	leal	(%r9,%r8), %r13d
               	movl	%esi, %esi
               	movl	%r13d, %r9d
               	xorq	%r9, %rsi
               	rorl	$0x18, %esi
               	leal	(%r10,%rsi), %r12d
               	movl	%r8d, %r8d
               	movl	%r12d, %r9d
               	xorq	%r9, %r8
               	rorl	$0x19, %r8d
               	movl	0x68(%rsp), %r9d
               	movl	0x78(%rsp), %r10d
               	addq	%r9, %r10
               	movl	0x98(%rsp), %r9d
               	movl	%r10d, %r11d
               	xorq	%r11, %r9
               	rorl	$0x10, %r9d
               	movl	0x88(%rsp), %r11d
               	leaq	(%r11,%r9), %rbx
               	movl	0x78(%rsp), %edi
               	movl	%ebx, %r11d
               	xorq	%r11, %rdi
               	rorl	$0x14, %edi
               	addq	%rdi, %r10
               	movl	%r9d, %r9d
               	movq	%r10, 0x58(%rsp)
               	movl	%r10d, %r10d
               	xorq	%r10, %r9
               	rorl	$0x18, %r9d
               	leaq	(%rbx,%r9), %r10
               	movl	%edi, %edi
               	movq	%r10, 0x50(%rsp)
               	movl	%r10d, %r10d
               	xorq	%r10, %rdi
               	rorl	$0x19, %edi
               	movl	0x6c(%rsp), %r10d
               	movl	0x7c(%rsp), %r11d
               	addq	%r11, %r10
               	movl	0x9c(%rsp), %ebx
               	movq	%r10, 0x48(%rsp)
               	movl	%r10d, %r10d
               	xorq	%r10, %rbx
               	rorl	$0x10, %ebx
               	movl	0x8c(%rsp), %r10d
               	addq	%rbx, %r10
               	movl	0x7c(%rsp), %ebp
               	movq	%r10, 0x40(%rsp)
               	movl	%r10d, %r10d
               	xorq	%r10, %rbp
               	rorl	$0x14, %ebp
               	movq	0x48(%rsp), %r10
               	addq	%rbp, %r10
               	movl	%ebx, %ebx
               	movq	%r10, 0x48(%rsp)
               	movl	%r10d, %r10d
               	xorq	%r10, %rbx
               	rorl	$0x18, %ebx
               	movq	0x40(%rsp), %r10
               	addq	%rbx, %r10
               	movl	%ebp, %ebp
               	movq	%r10, 0x40(%rsp)
               	movl	%r10d, %r10d
               	xorq	%r10, %rbp
               	rorl	$0x19, %ebp
               	addl	%r8d, %r14d
               	movl	%ebx, %ebx
               	movl	%r14d, %r10d
               	xorq	%r10, %rbx
               	rorl	$0x10, %ebx
               	movq	0x50(%rsp), %r10
               	addq	%rbx, %r10
               	movl	%r8d, %r8d
               	movq	%r10, 0x50(%rsp)
               	movl	%r10d, %r10d
               	xorq	%r10, %r8
               	rorl	$0x14, %r8d
               	leal	(%r14,%r8), %r10d
               	movl	%r10d, 0x60(%rsp)
               	movl	%ebx, %ebx
               	movl	%r10d, %r10d
               	xorq	%r10, %rbx
               	rorl	$0x18, %ebx
               	movl	%ebx, 0x9c(%rsp)
               	movq	0x50(%rsp), %r10
               	addl	%ebx, %r10d
               	movl	%r10d, 0x88(%rsp)
               	movl	%r8d, %r8d
               	movl	%r10d, %r10d
               	xorq	%r10, %r8
               	rorl	$0x19, %r8d
               	movl	%r8d, 0x74(%rsp)
               	leal	(%r13,%rdi), %r10d
               	movl	%edx, %edx
               	movl	%r10d, %r8d
               	xorq	%r8, %rdx
               	rorl	$0x10, %edx
               	movq	0x40(%rsp), %r11
               	addl	%edx, %r11d
               	movl	%edi, %r8d
               	movl	%r11d, %edi
               	xorq	%rdi, %r8
               	rorl	$0x14, %r8d
               	addl	%r8d, %r10d
               	movl	%r10d, 0x64(%rsp)
               	movl	%edx, %edx
               	movl	%r10d, %r10d
               	xorq	%r10, %rdx
               	rorl	$0x18, %edx
               	movl	%edx, 0x90(%rsp)
               	leal	(%r11,%rdx), %r10d
               	movl	%r10d, 0x8c(%rsp)
               	movl	%r8d, %edx
               	movl	%r10d, %r8d
               	xorq	%r8, %rdx
               	rorl	$0x19, %edx
               	movl	%edx, 0x78(%rsp)
               	movq	0x58(%rsp), %r8
               	addl	%ebp, %r8d
               	movl	%esi, %edx
               	movl	%r8d, %esi
               	xorq	%rsi, %rdx
               	rorl	$0x10, %edx
               	leal	(%r15,%rdx), %r10d
               	movl	%ebp, %esi
               	movl	%r10d, %r11d
               	xorq	%r11, %rsi
               	rorl	$0x14, %esi
               	addl	%esi, %r8d
               	movl	%r8d, 0x68(%rsp)
               	movl	%edx, %edx
               	movl	%r8d, %r8d
               	xorq	%r8, %rdx
               	rorl	$0x18, %edx
               	movl	%edx, 0x94(%rsp)
               	leal	(%r10,%rdx), %r8d
               	movl	%r8d, 0x80(%rsp)
               	movl	%esi, %edx
               	movl	%r8d, %esi
               	xorq	%rsi, %rdx
               	rorl	$0x19, %edx
               	movl	%edx, 0x7c(%rsp)
               	movq	0x48(%rsp), %rsi
               	addl	%eax, %esi
               	movl	%r9d, %edx
               	movl	%esi, %r8d
               	xorq	%r8, %rdx
               	rorl	$0x10, %edx
               	leal	(%r12,%rdx), %r8d
               	movl	%eax, %eax
               	movl	%r8d, %r9d
               	xorq	%r9, %rax
               	rorl	$0x14, %eax
               	addl	%eax, %esi
               	movl	%esi, 0x6c(%rsp)
               	movl	%edx, %edx
               	movl	%esi, %esi
               	xorq	%rsi, %rdx
               	rorl	$0x18, %edx
               	movl	%edx, 0x98(%rsp)
               	addl	%r8d, %edx
               	movl	%edx, 0x84(%rsp)
               	movl	%eax, %eax
               	movl	%edx, %edx
               	xorq	%rdx, %rax
               	rorl	$0x19, %eax
               	movl	%eax, 0x70(%rsp)
               	incl	%ecx
               	nopl	(%rax)
               	cmpl	$0xa, %ecx
               	jl	<addr>
               	movl	0x60(%rsp), %eax
               	leal	0x61707865(%rax), %ecx
               	movq	0x38(%rsp), %rax
               	movl	%ecx, (%rax)
               	movl	0x64(%rsp), %ecx
               	addl	$0x3320646e, %ecx       # imm = 0x3320646E
               	movl	%ecx, 0x4(%rax)
               	movl	0x68(%rsp), %ecx
               	addl	$0x79622d32, %ecx       # imm = 0x79622D32
               	movl	%ecx, 0x8(%rax)
               	movl	0x6c(%rsp), %ecx
               	addl	$0x6b206574, %ecx       # imm = 0x6B206574
               	movl	%ecx, 0xc(%rax)
               	movl	0x70(%rsp), %ecx
               	addl	$0x3020100, %ecx        # imm = 0x3020100
               	movl	%ecx, 0x10(%rax)
               	movl	0x74(%rsp), %ecx
               	addl	$0x7060504, %ecx        # imm = 0x7060504
               	movl	%ecx, 0x14(%rax)
               	movl	0x78(%rsp), %ecx
               	addl	$0xb0a0908, %ecx        # imm = 0xB0A0908
               	movl	%ecx, 0x18(%rax)
               	movl	0x7c(%rsp), %ecx
               	addl	$0xf0e0d0c, %ecx        # imm = 0xF0E0D0C
               	movl	%ecx, 0x1c(%rax)
               	movl	0x80(%rsp), %ecx
               	addl	$0x13121110, %ecx       # imm = 0x13121110
               	movl	%ecx, 0x20(%rax)
               	movl	0x84(%rsp), %ecx
               	addl	$0x17161514, %ecx       # imm = 0x17161514
               	movl	%ecx, 0x24(%rax)
               	movl	0x88(%rsp), %ecx
               	addl	$0x1b1a1918, %ecx       # imm = 0x1B1A1918
               	movl	%ecx, 0x28(%rax)
               	movl	0x8c(%rsp), %ecx
               	addl	$0x1f1e1d1c, %ecx       # imm = 0x1F1E1D1C
               	movl	%ecx, 0x2c(%rax)
               	movl	0x90(%rsp), %ecx
               	incl	%ecx
               	movl	%ecx, 0x30(%rax)
               	movl	0x94(%rsp), %ecx
               	addl	$0x9000000, %ecx        # imm = 0x9000000
               	movl	%ecx, 0x34(%rax)
               	movl	0x98(%rsp), %ecx
               	addl	$0x4a000000, %ecx       # imm = 0x4A000000
               	movl	%ecx, 0x38(%rax)
               	movl	0x9c(%rsp), %ecx
               	movl	%ecx, 0x3c(%rax)
               	popq	%rbx
               	popq	%rbp
               	popq	%r12
               	popq	%r13
               	popq	%r14
               	popq	%r15
               	addq	$0x78, %rsp
               	retq

<main>:
               	subq	$0x48, %rsp
               	leaq	(%rsp), %rdi
               	leaq	<rip>, %rsi # <addr>
               	callq	<addr>
               	xorl	%eax, %eax
               	cmpl	$0xe4e7f110, (%rsp)     # imm = 0xE4E7F110
               	je	<addr>
               	incl	%eax
               	addq	$0x48, %rsp
               	retq
               	movl	$0x1, %eax
               	cmpl	$0x15593bd1, 0x4(%rsp)  # imm = 0x15593BD1
               	jne	<addr>
               	movl	$0x2, %eax
               	cmpl	$0x1fdd0f50, 0x8(%rsp)  # imm = 0x1FDD0F50
               	jne	<addr>
               	movl	$0x3, %eax
               	cmpl	$0xc47120a3, 0xc(%rsp)  # imm = 0xC47120A3
               	jne	<addr>
               	movl	$0x4, %eax
               	cmpl	$0xc7f4d1c7, 0x10(%rsp) # imm = 0xC7F4D1C7
               	jne	<addr>
               	movl	$0x5, %eax
               	cmpl	$0x368c033, 0x14(%rsp)  # imm = 0x368C033
               	jne	<addr>
               	movl	$0x6, %eax
               	cmpl	$0x9aaa2204, 0x18(%rsp) # imm = 0x9AAA2204
               	jne	<addr>
               	movl	$0x7, %eax
               	cmpl	$0x4e6cd4c3, 0x1c(%rsp) # imm = 0x4E6CD4C3
               	jne	<addr>
               	movl	$0x8, %eax
               	cmpl	$0x466482d2, 0x20(%rsp) # imm = 0x466482D2
               	jne	<addr>
               	movl	$0x9, %eax
               	cmpl	$0x9aa9f07, 0x24(%rsp)  # imm = 0x9AA9F07
               	jne	<addr>
               	movl	$0xa, %eax
               	cmpl	$0x5d7c214, 0x28(%rsp)  # imm = 0x5D7C214
               	jne	<addr>
               	movl	$0xb, %eax
               	cmpl	$0xa2028bd9, 0x2c(%rsp) # imm = 0xA2028BD9
               	jne	<addr>
               	movl	$0xc, %eax
               	cmpl	$0xd19c12b5, 0x30(%rsp) # imm = 0xD19C12B5
               	jne	<addr>
               	movl	$0xd, %eax
               	cmpl	$0xb94e16de, 0x34(%rsp) # imm = 0xB94E16DE
               	jne	<addr>
               	movl	$0xe, %eax
               	cmpl	$0xe883d0cb, 0x38(%rsp) # imm = 0xE883D0CB
               	jne	<addr>
               	movl	$0xf, %eax
               	cmpl	$0x4e3c50a2, 0x3c(%rsp) # imm = 0x4E3C50A2
               	jne	<addr>
               	xorl	%eax, %eax
               	addq	$0x48, %rsp
               	retq
