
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
               	xorl	%r13d, %r13d
               	movl	0x60(%rsp), %eax
               	movl	0x70(%rsp), %ebp
               	leal	(%rax,%rbp), %ecx
               	movl	%ecx, %ebx
               	xorl	0x90(%rsp), %ebx
               	rorl	$0x10, %ebx
               	movl	%ebx, %eax
               	addl	0x80(%rsp), %eax
               	xorl	%eax, %ebp
               	rorl	$0x14, %ebp
               	leal	(%rcx,%rbp), %r11d
               	xorl	%r11d, %ebx
               	rorl	$0x18, %ebx
               	addl	%ebx, %eax
               	movq	%rax, 0x40(%rsp)
               	xorl	0x40(%rsp), %ebp
               	rorl	$0x19, %ebp
               	movl	0x64(%rsp), %ecx
               	movl	%ecx, %edx
               	addl	0x74(%rsp), %edx
               	movl	%edx, %edi
               	xorl	0x94(%rsp), %edi
               	rorl	$0x10, %edi
               	movl	%edi, %ecx
               	addl	0x84(%rsp), %ecx
               	movl	%ecx, %r8d
               	xorl	0x74(%rsp), %r8d
               	rorl	$0x14, %r8d
               	leal	(%rdx,%r8), %eax
               	movq	%rax, 0x50(%rsp)
               	xorl	0x50(%rsp), %edi
               	rorl	$0x18, %edi
               	leal	(%rcx,%rdi), %eax
               	movq	%rax, 0x48(%rsp)
               	xorl	0x48(%rsp), %r8d
               	rorl	$0x19, %r8d
               	movl	0x68(%rsp), %ecx
               	movl	%ecx, %edx
               	addl	0x78(%rsp), %edx
               	movl	%edx, %r9d
               	xorl	0x98(%rsp), %r9d
               	rorl	$0x10, %r9d
               	movl	%r9d, %ecx
               	addl	0x88(%rsp), %ecx
               	movl	%ecx, %esi
               	xorl	0x78(%rsp), %esi
               	rorl	$0x14, %esi
               	leal	(%rdx,%rsi), %eax
               	movq	%rax, 0x58(%rsp)
               	xorl	0x58(%rsp), %r9d
               	rorl	$0x18, %r9d
               	leal	(%rcx,%r9), %r15d
               	xorl	%r15d, %esi
               	rorl	$0x19, %esi
               	movl	0x6c(%rsp), %ecx
               	movl	%ecx, %r10d
               	addl	0x7c(%rsp), %r10d
               	movl	%r10d, %eax
               	xorl	0x9c(%rsp), %eax
               	rorl	$0x10, %eax
               	movl	%eax, %edx
               	addl	0x8c(%rsp), %edx
               	movl	%edx, %ecx
               	xorl	0x7c(%rsp), %ecx
               	rorl	$0x14, %ecx
               	leal	(%r10,%rcx), %r12d
               	xorl	%r12d, %eax
               	rorl	$0x18, %eax
               	leal	(%rdx,%rax), %r14d
               	xorl	%r14d, %ecx
               	rorl	$0x19, %ecx
               	leal	(%r11,%r8), %edx
               	xorl	%edx, %eax
               	rorl	$0x10, %eax
               	leal	(%r15,%rax), %r11d
               	xorl	%r11d, %r8d
               	rorl	$0x14, %r8d
               	addl	%r8d, %edx
               	movl	%edx, 0x60(%rsp)
               	xorl	%edx, %eax
               	rorl	$0x18, %eax
               	movl	%eax, 0x9c(%rsp)
               	addl	%r11d, %eax
               	movl	%eax, 0x88(%rsp)
               	xorl	%eax, %r8d
               	rorl	$0x19, %r8d
               	movl	%r8d, 0x74(%rsp)
               	movq	0x50(%rsp), %rax
               	addl	%esi, %eax
               	xorl	%eax, %ebx
               	rorl	$0x10, %ebx
               	leal	(%r14,%rbx), %r8d
               	xorl	%r8d, %esi
               	rorl	$0x14, %esi
               	addl	%esi, %eax
               	movl	%eax, 0x64(%rsp)
               	xorl	%eax, %ebx
               	rorl	$0x18, %ebx
               	movl	%ebx, 0x90(%rsp)
               	leal	(%r8,%rbx), %eax
               	movl	%eax, 0x8c(%rsp)
               	xorl	%eax, %esi
               	rorl	$0x19, %esi
               	movl	%esi, 0x78(%rsp)
               	movq	0x58(%rsp), %rax
               	addl	%ecx, %eax
               	xorl	%eax, %edi
               	rorl	$0x10, %edi
               	movq	0x40(%rsp), %rsi
               	addl	%edi, %esi
               	xorl	%esi, %ecx
               	rorl	$0x14, %ecx
               	addl	%ecx, %eax
               	movl	%eax, 0x68(%rsp)
               	xorl	%eax, %edi
               	rorl	$0x18, %edi
               	movl	%edi, 0x94(%rsp)
               	leal	(%rsi,%rdi), %eax
               	movl	%eax, 0x80(%rsp)
               	xorl	%eax, %ecx
               	rorl	$0x19, %ecx
               	movl	%ecx, 0x7c(%rsp)
               	leal	(%r12,%rbp), %eax
               	xorl	%eax, %r9d
               	rorl	$0x10, %r9d
               	movq	0x48(%rsp), %rdx
               	addl	%r9d, %edx
               	xorl	%edx, %ebp
               	rorl	$0x14, %ebp
               	addl	%ebp, %eax
               	movl	%eax, 0x6c(%rsp)
               	xorl	%eax, %r9d
               	rorl	$0x18, %r9d
               	movl	%r9d, 0x98(%rsp)
               	leal	(%rdx,%r9), %eax
               	movl	%eax, 0x84(%rsp)
               	xorl	%eax, %ebp
               	rorl	$0x19, %ebp
               	movl	%ebp, 0x70(%rsp)
               	incl	%r13d
               	cmpl	$0xa, %r13d
               	jl	<addr>
               	movl	0x60(%rsp), %eax
               	addl	$0x61707865, %eax       # imm = 0x61707865
               	movq	0x38(%rsp), %rcx
               	movl	%eax, (%rcx)
               	movl	0x64(%rsp), %eax
               	addl	$0x3320646e, %eax       # imm = 0x3320646E
               	movl	%eax, 0x4(%rcx)
               	movl	0x68(%rsp), %eax
               	addl	$0x79622d32, %eax       # imm = 0x79622D32
               	movl	%eax, 0x8(%rcx)
               	movl	0x6c(%rsp), %eax
               	addl	$0x6b206574, %eax       # imm = 0x6B206574
               	movl	%eax, 0xc(%rcx)
               	movl	0x70(%rsp), %eax
               	addl	$0x3020100, %eax        # imm = 0x3020100
               	movl	%eax, 0x10(%rcx)
               	movl	0x74(%rsp), %eax
               	addl	$0x7060504, %eax        # imm = 0x7060504
               	movl	%eax, 0x14(%rcx)
               	movl	0x78(%rsp), %eax
               	addl	$0xb0a0908, %eax        # imm = 0xB0A0908
               	movl	%eax, 0x18(%rcx)
               	movl	0x7c(%rsp), %eax
               	addl	$0xf0e0d0c, %eax        # imm = 0xF0E0D0C
               	movl	%eax, 0x1c(%rcx)
               	movl	0x80(%rsp), %eax
               	addl	$0x13121110, %eax       # imm = 0x13121110
               	movl	%eax, 0x20(%rcx)
               	movl	0x84(%rsp), %eax
               	addl	$0x17161514, %eax       # imm = 0x17161514
               	movl	%eax, 0x24(%rcx)
               	movl	0x88(%rsp), %eax
               	addl	$0x1b1a1918, %eax       # imm = 0x1B1A1918
               	movl	%eax, 0x28(%rcx)
               	movl	0x8c(%rsp), %eax
               	addl	$0x1f1e1d1c, %eax       # imm = 0x1F1E1D1C
               	movl	%eax, 0x2c(%rcx)
               	movl	0x90(%rsp), %eax
               	incl	%eax
               	movl	%eax, 0x30(%rcx)
               	movl	0x94(%rsp), %eax
               	addl	$0x9000000, %eax        # imm = 0x9000000
               	movl	%eax, 0x34(%rcx)
               	movl	0x98(%rsp), %eax
               	addl	$0x4a000000, %eax       # imm = 0x4A000000
               	movl	%eax, 0x38(%rcx)
               	movl	0x9c(%rsp), %eax
               	movl	%eax, 0x3c(%rcx)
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
